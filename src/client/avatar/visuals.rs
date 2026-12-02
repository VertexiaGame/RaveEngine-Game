use super::image::*;
use super::store::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType, TextureFormatPixelInfo as _,
};
use bevy::prelude::*;
use lightyear::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::client::player::animation::{AvatarAnimState, AvatarLimb, AvatarLimbKind, AvatarRig};
use crate::client::{CharacterVisualsSpawned, PlayerVisualChild, PlaytestState, is_playtesting};
use crate::common::core::assets::resolve_asset_path;
use crate::common::game::assets::meshdata::{build_bevy_mesh, load_obj_preserve_origin};
use crate::common::net::avatar::{
    AVATAR_MAX_ASSET_BYTES, AvatarAppearance, mesh_key, parse_key, texture_key,
};

pub(crate) fn paint_mesh(
    people_meshes: &mut Query<(
        Entity,
        Option<&Name>,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&Mesh3d>,
        Option<&mut Visibility>,
    )>,
    mats: &mut Assets<StandardMaterial>,
    entity: Entity,
    base: Color,
    texture: Option<Handle<Image>>,
) {
    let Ok((_, _, mut slot, _, _)) = people_meshes.get_mut(entity) else {
        return;
    };
    slot.0 = mats.add(body_mat(base, texture));
}

#[allow(clippy::too_many_arguments)]
pub fn apply_look(
    mut commands: Commands,
    people: Query<(Entity, &AvatarAppearance), (Without<Replicate>, With<CharacterVisualsSpawned>)>,
    roots: Query<(Entity, &PlayerVisualChild, &AvatarAnimState)>,
    rigs: Query<&AvatarRig>,
    limbs: Query<&AvatarLimb>,
    mut states: Query<&mut AvatarVisualState>,
    mut people_meshes: Query<(
        Entity,
        Option<&Name>,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&Mesh3d>,
        Option<&mut Visibility>,
    )>,
    kids: Query<&Children>,
    mut store: ResMut<ClientAvatarStore>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut root_by_parent: HashMap<Entity, Entity> = HashMap::new();
    for (root, kid, _) in &roots {
        root_by_parent.insert(kid.parent, root);
    }
    for (player, person) in &people {
        let Some(&root) = root_by_parent.get(&player) else {
            continue;
        };
        if states.get(player).is_err() {
            commands.entity(player).insert(AvatarVisualState::default());
            continue;
        }
        let Ok(mut state) = states.get_mut(player) else {
            continue;
        };
        let changed = state.applied.as_ref() != Some(person);
        let fresh = state.version_seen != store.version;
        if !changed && !fresh {
            continue;
        }
        let rig = match rigs.get(root) {
            Ok(r) => r,
            Err(_) => continue,
        };

        let skins = build_skins(person, &mut store, &mut images);
        paint_limbs(person, &skins, rig, &kids, &mut people_meshes, &mut mats);
        paint_body(person, &skins, root, &limbs, &kids, &mut people_meshes, &mut mats);
        sync_hats(person, &mut state, rig, &store, &mut mats, &mut commands);
        sync_tool(person, root, &mut state, &store, &mut mats, &mut commands);

        state.applied = Some(person.clone());
        state.version_seen = store.version;
    }
}

pub(crate) struct Skins {
    head: Option<Handle<Image>>,
    torso: Option<Handle<Image>>,
    left_arm: Option<Handle<Image>>,
    right_arm: Option<Handle<Image>>,
    left_leg: Option<Handle<Image>>,
    right_leg: Option<Handle<Image>>,
    tee: Option<Handle<Image>>,
}

pub(crate) fn build_skins(
    person: &AvatarAppearance,
    store: &mut ClientAvatarStore,
    images: &mut Assets<Image>,
) -> Skins {
    let face_key = (person.face > 0).then(|| texture_key("faces", person.face));
    let shirt_key = (person.shirt > 0).then(|| texture_key("shirts", person.shirt));
    let pants_key = (person.pants > 0).then(|| texture_key("pants", person.pants));
    let tee_key = (person.tshirt > 0).then(|| texture_key("tshirts", person.tshirt));

    let mut stack: Vec<Vec<u8>> = Vec::new();
    let head_color = person.head();
    if person.face > 0 {
        stack.extend(layer_data(store, face_key.as_deref()));
    } else {
        stack.extend(face_bytes(store));
    }
    let head = cached_img(
        store,
        images,
        format!(
            "head:{}:{}",
            if person.face > 0 { person.face } else { 0 },
            color_hex(head_color)
        ),
        head_color,
        &stack,
    );

    stack.clear();
    stack.extend(layer_data(store, pants_key.as_deref()));
    stack.extend(layer_data(store, shirt_key.as_deref()));
    let torso = cached_img(
        store,
        images,
        format!(
            "torso:{}+{}:{}:{}:{}",
            person.pants,
            person.shirt,
            pants_key.as_ref().is_some_and(|key| store.raw_png.contains_key(key)),
            shirt_key.as_ref().is_some_and(|key| store.raw_png.contains_key(key)),
            color_hex(person.torso())
        ),
        person.torso(),
        &stack,
    );

    stack.clear();
    stack.extend(layer_data(store, shirt_key.as_deref()));
    let arm_layers = stack.clone();
    let left_arm = cached_img(
        store,
        images,
        format!("larm:{}:{}", person.shirt, color_hex(person.left_arm())),
        person.left_arm(),
        &arm_layers,
    );
    let right_arm = cached_img(
        store,
        images,
        format!("rarm:{}:{}", person.shirt, color_hex(person.right_arm())),
        person.right_arm(),
        &arm_layers,
    );

    stack.clear();
    stack.extend(layer_data(store, pants_key.as_deref()));
    let leg_layers = stack.clone();
    let left_leg = cached_img(
        store,
        images,
        format!("lleg:{}:{}", person.pants, color_hex(person.left_leg())),
        person.left_leg(),
        &leg_layers,
    );
    let right_leg = cached_img(
        store,
        images,
        format!("rleg:{}:{}", person.pants, color_hex(person.right_leg())),
        person.right_leg(),
        &leg_layers,
    );

    let tee = tee_key
        .as_deref()
        .and_then(|k| store.textures.get(k))
        .cloned();

    Skins {
        head,
        torso,
        left_arm,
        right_arm,
        left_leg,
        right_leg,
        tee,
    }
}

pub(crate) fn paint_limbs(
    person: &AvatarAppearance,
    skins: &Skins,
    rig: &AvatarRig,
    kids: &Query<&Children>,
    people_meshes: &mut Query<(
        Entity,
        Option<&Name>,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&Mesh3d>,
        Option<&mut Visibility>,
    )>,
    mats: &mut Assets<StandardMaterial>,
) {
    for (index, kind) in AvatarLimbKind::ALL.iter().enumerate() {
        let pivot = rig.limbs[index];
        let (base, tex) = match kind {
            AvatarLimbKind::Head => (person.head(), skins.head.clone()),
            AvatarLimbKind::LeftArm => (person.left_arm(), skins.left_arm.clone()),
            AvatarLimbKind::RightArm => (person.right_arm(), skins.right_arm.clone()),
            AvatarLimbKind::LeftLeg => (person.left_leg(), skins.left_leg.clone()),
            AvatarLimbKind::RightLeg => (person.right_leg(), skins.right_leg.clone()),
        };
        let Ok(pivot_kids) = kids.get(pivot) else {
            continue;
        };
        for kid in pivot_kids.iter() {
            let entity = kid;
            let Ok((_, name_opt, _, _, _)) = people_meshes.get(entity) else {
                continue;
            };
            if name_opt.is_some() {
                continue;
            }
            paint_mesh(people_meshes, mats, entity, base, tex.clone());
        }
    }
}

pub(crate) fn paint_body(
    person: &AvatarAppearance,
    skins: &Skins,
    root: Entity,
    limbs: &Query<&AvatarLimb>,
    kids: &Query<&Children>,
    people_meshes: &mut Query<(
        Entity,
        Option<&Name>,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&Mesh3d>,
        Option<&mut Visibility>,
    )>,
    mats: &mut Assets<StandardMaterial>,
) {
    let Ok(root_kids) = kids.get(root) else {
        return;
    };
    for kid in root_kids.iter() {
        let entity = kid;
        if limbs.get(entity).is_ok() {
            continue;
        }
        let Ok((_, name_opt, _, _, _)) = people_meshes.get(entity) else {
            continue;
        };
        let name = name_opt.map(|n| n.as_str()).map_or("", |n| n);
        if name == "Torso" {
            paint_mesh(
                people_meshes,
                mats,
                entity,
                person.torso(),
                skins.torso.clone(),
            );
        } else if name == "TShirt" {
            paint_tee(person, skins, entity, people_meshes, mats);
        }
    }
}

pub(crate) fn paint_tee(
    person: &AvatarAppearance,
    skins: &Skins,
    entity: Entity,
    people_meshes: &mut Query<(
        Entity,
        Option<&Name>,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&Mesh3d>,
        Option<&mut Visibility>,
    )>,
    mats: &mut Assets<StandardMaterial>,
) {
    if person.tshirt > 0 && skins.tee.is_some() {
        if let Ok((_, _, _, _, Some(mut vis))) = people_meshes.get_mut(entity) {
            *vis = Visibility::Inherited;
        }
        let mut mat = body_mat(Color::WHITE, skins.tee.clone());
        mat.alpha_mode = AlphaMode::Blend;
        mat.double_sided = true;
        let handle = mats.add(mat);
        if let Ok((_, _, mut slot, _, _)) = people_meshes.get_mut(entity) {
            slot.0 = handle;
        }
    } else if let Ok((_, _, _, _, Some(mut vis))) = people_meshes.get_mut(entity) {
        *vis = Visibility::Hidden;
    }
}

pub(crate) fn sync_hats(
    person: &AvatarAppearance,
    state: &mut AvatarVisualState,
    rig: &AvatarRig,
    store: &ClientAvatarStore,
    mats: &mut Assets<StandardMaterial>,
    commands: &mut Commands,
) {
    let wanted: Vec<i32> = person.hats().into_iter().filter(|h| *h > 0).collect();
    let current: Vec<i32> = state
        .applied
        .as_ref()
        .map(|a| a.hats().into_iter().filter(|h| *h > 0).collect())
        .map_or(Vec::new(), |v| v);
    if wanted == current && state.version_seen == store.version {
        return;
    }
    for hat in state.hats.drain(..) {
        if commands.get_entity(hat).is_ok() {
            commands.entity(hat).despawn();
        }
    }
    let Some(head_idx) = AvatarLimbKind::ALL
        .iter()
        .position(|k| *k == AvatarLimbKind::Head)
    else {
        return;
    };
    let head_pivot = rig.limbs[head_idx];
    for hat_id in wanted.iter() {
        let mesh_id = mesh_key("hat", *hat_id);
        let tex_id = texture_key("hat", *hat_id);
        let Some(mesh) = store.meshes.get(&mesh_id).cloned() else {
            continue;
        };
        let tex = store.textures.get(&tex_id).cloned();
        let mat = mats.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: tex,
            perceptual_roughness: 0.7,
            double_sided: true,
            alpha_mode: store.texture_alpha_mode(&tex_id),
            ..default()
        });
        let pivot = AvatarLimbKind::Head.pivot();
        let hat = commands
            .spawn((
                Name::new(format!("Hat{hat_id}")),
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                Transform::from_translation(-pivot),
                GlobalTransform::default(),
                Visibility::Inherited,
            ))
            .id();
        commands.entity(head_pivot).add_child(hat);
        state.hats.push(hat);
    }
}

pub(crate) fn sync_tool(
    person: &AvatarAppearance,
    root: Entity,
    state: &mut AvatarVisualState,
    store: &ClientAvatarStore,
    mats: &mut Assets<StandardMaterial>,
    commands: &mut Commands,
) {
    let wanted = person.tool;
    let current = state.applied.as_ref().map_or(0, |a| a.tool);
    if wanted == current && state.version_seen == store.version {
        return;
    }
    if let Some(instance) = state.tool.take() {
        if commands.get_entity(instance).is_ok() {
            commands.entity(instance).despawn();
        }
    }
    if wanted <= 0 {
        return;
    }
    let Some(mesh) = store.meshes.get(&mesh_key("gear", wanted)).cloned() else {
        return;
    };
    let tex_id = texture_key("gear", wanted);
    let tex = store.textures.get(&tex_id).cloned();
    let mat = mats.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: tex,
        perceptual_roughness: 0.7,
        double_sided: true,
        alpha_mode: store.texture_alpha_mode(&tex_id),
        ..default()
    });
    let instance = commands
        .spawn((
            Name::new(format!("Tool{wanted}")),
            Transform::default(),
            GlobalTransform::default(),
            Visibility::Inherited,
        ))
        .id();
    let visual = commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::default(),
            GlobalTransform::default(),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(instance).add_child(visual);
    commands.entity(root).add_child(instance);
    state.tool = Some(instance);
}
