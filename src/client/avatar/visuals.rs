use std::collections::HashMap;

use bevy::prelude::*;
use lightyear::prelude::*;

use super::image::body_mat;
use super::store::{AccessoryAssets, ClientAvatarStore};
use crate::client::player::animation::{
    AvatarAnimState, AvatarLimb, AvatarLimbKind, AvatarRig, TOOL_ARM_POSE, TOOL_ARM_POSE_OFFSET,
    TOOL_FORWARD_SHIFT,
};
use crate::client::{CharacterVisualsSpawned, PlayerVisualChild};
use crate::common::net::avatar::{AvatarAppearance, ShopItem};

pub(crate) struct WornAccessory {
    pub(crate) id: i32,
    pub(crate) visual: Entity,
    assets: AccessoryAssets,
}

#[derive(Component, Default)]
pub struct AvatarVisualState {
    pub applied: Option<AvatarAppearance>,
    pub(crate) hats: Vec<WornAccessory>,
    pub tool: Option<Entity>,
    pub version_seen: u64,
    root: Option<Entity>,
    tool_visual: Option<WornAccessory>,
    skins: Option<Skins>,
}

type BodyMeshes<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Name>,
        &'static mut MeshMaterial3d<StandardMaterial>,
        Option<&'static mut Visibility>,
    ),
>;

pub fn apply_look(
    mut commands: Commands,
    people: Query<(Entity, &AvatarAppearance), (Without<Replicate>, With<CharacterVisualsSpawned>)>,
    roots: Query<(Entity, &PlayerVisualChild), With<AvatarAnimState>>,
    rigs: Query<&AvatarRig>,
    limbs: Query<&AvatarLimb>,
    mut states: Query<&mut AvatarVisualState>,
    mut body_meshes: BodyMeshes,
    kids: Query<&Children>,
    mut store: ResMut<ClientAvatarStore>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let root_by_parent: HashMap<_, _> = roots
        .iter()
        .map(|(root, child)| (child.parent, root))
        .collect();
    store.prune_skins(&images);
    for (player, person) in &people {
        let Some(&root) = root_by_parent.get(&player) else {
            continue;
        };
        let Ok(mut state) = states.get_mut(player) else {
            commands.entity(player).insert(AvatarVisualState::default());
            continue;
        };
        let root_changed = state.root != Some(root);
        if !root_changed
            && state.applied.as_ref() == Some(person)
            && state.version_seen == store.version
        {
            continue;
        }
        let Ok(rig) = rigs.get(root) else {
            continue;
        };
        if root_changed {
            for hat in state.hats.drain(..) {
                commands.entity(hat.visual).try_despawn();
            }
            despawn_tool(&mut state, &mut commands);
            state.root = Some(root);
        }
        let skins = build_skins(person, &mut store, &mut images);
        if root_changed || state.skins.as_ref() != Some(&skins) {
            paint_body(
                &skins,
                root,
                rig,
                &limbs,
                &kids,
                &mut body_meshes,
                &mut mats,
            );
            state.skins = Some(skins);
        }
        sync_hats(person, &mut state, rig, &store, &mut mats, &mut commands);
        sync_tool(person, rig, &mut state, &store, &mut mats, &mut commands);

        state.applied = Some(person.clone());
        state.version_seen = store.version;
    }
}

#[derive(PartialEq)]
struct BodySkin {
    base: Color,
    texture: Option<Handle<Image>>,
}

impl BodySkin {
    fn material(&self, mats: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        mats.add(body_mat(self.base, self.texture.clone()))
    }
}

#[derive(PartialEq)]
pub(crate) struct Skins {
    limbs: [BodySkin; AvatarLimbKind::ALL.len()],
    torso: BodySkin,
    tee: Option<Handle<Image>>,
}

impl Skins {
    #[cfg(test)]
    pub(super) fn torso_texture(&self) -> Option<&Handle<Image>> {
        self.torso.texture.as_ref()
    }
}

pub(crate) fn build_skins(
    person: &AvatarAppearance,
    store: &mut ClientAvatarStore,
    images: &mut Assets<Image>,
) -> Skins {
    let texture_id = |item, id| store.texture(item, id).map(|texture| texture.image.id());
    let shirt = texture_id(ShopItem::Shirt, person.shirt);
    let pants = texture_id(ShopItem::Pants, person.pants);
    let face = texture_id(ShopItem::Face, person.face).or_else(|| store.default_face(images));
    let tee = store
        .texture(ShopItem::TShirt, person.tshirt)
        .map(|texture| texture.image.clone());
    let mut skin = |base, layers| BodySkin {
        base,
        texture: store.skin(images, base, layers),
    };
    Skins {
        limbs: AvatarLimbKind::ALL.map(|limb| {
            let (base, layer) = match limb {
                AvatarLimbKind::Head => (person.head(), face),
                AvatarLimbKind::LeftArm => (person.left_arm(), shirt),
                AvatarLimbKind::RightArm => (person.right_arm(), shirt),
                AvatarLimbKind::LeftLeg => (person.left_leg(), pants),
                AvatarLimbKind::RightLeg => (person.right_leg(), pants),
            };
            skin(base, [layer, None])
        }),
        torso: skin(person.torso(), [pants, shirt]),
        tee,
    }
}

fn paint_body(
    skins: &Skins,
    root: Entity,
    rig: &AvatarRig,
    limbs: &Query<&AvatarLimb>,
    kids: &Query<&Children>,
    body_meshes: &mut BodyMeshes,
    mats: &mut Assets<StandardMaterial>,
) {
    for (pivot, skin) in rig.limbs.into_iter().zip(&skins.limbs) {
        let Ok(children) = kids.get(pivot) else {
            continue;
        };
        for child in children.iter() {
            if let Ok((None, mut material, _)) = body_meshes.get_mut(child) {
                material.0 = skin.material(mats);
            }
        }
    }
    let Ok(children) = kids.get(root) else {
        return;
    };
    for child in children.iter() {
        if limbs.contains(child) {
            continue;
        }
        let Ok((Some(name), mut material, visibility)) = body_meshes.get_mut(child) else {
            continue;
        };
        match name.as_str() {
            "Torso" => material.0 = skins.torso.material(mats),
            "TShirt" => {
                if let Some(mut visibility) = visibility {
                    *visibility = if skins.tee.is_some() {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                }
                if let Some(texture) = &skins.tee {
                    material.0 = mats.add(StandardMaterial {
                        alpha_mode: AlphaMode::Blend,
                        double_sided: true,
                        ..body_mat(Color::WHITE, Some(texture.clone()))
                    });
                } else {
                    material.0 = Handle::default();
                }
            }
            _ => {}
        }
    }
}

fn update_accessory(
    visual: &mut WornAccessory,
    assets: AccessoryAssets,
    mats: &mut Assets<StandardMaterial>,
    commands: &mut Commands,
) {
    if visual.assets != assets {
        commands
            .entity(visual.visual)
            .insert(assets.components(mats));
        visual.assets = assets;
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
    let head = AvatarLimbKind::Head;
    let Some(head_index) = AvatarLimbKind::ALL.iter().position(|limb| *limb == head) else {
        return;
    };
    let mut previous = std::mem::take(&mut state.hats);
    for id in person.hats() {
        let Some(assets) = store.accessory(ShopItem::Hat, id) else {
            continue;
        };
        let hat = if let Some(index) = previous
            .iter()
            .position(|hat| hat.id == id && commands.get_entity(hat.visual).is_ok())
        {
            let mut hat = previous.swap_remove(index);
            update_accessory(&mut hat, assets, mats, commands);
            hat
        } else {
            let visual = commands
                .spawn((
                    Name::new(format!("Hat{id}")),
                    assets.components(mats),
                    Transform::from_translation(-head.pivot()),
                    Visibility::Inherited,
                    ChildOf(rig.limbs[head_index]),
                ))
                .id();
            WornAccessory { id, visual, assets }
        };
        state.hats.push(hat);
    }
    for hat in previous {
        commands.entity(hat.visual).try_despawn();
    }
}

pub(crate) fn sync_tool(
    person: &AvatarAppearance,
    rig: &AvatarRig,
    state: &mut AvatarVisualState,
    store: &ClientAvatarStore,
    mats: &mut Assets<StandardMaterial>,
    commands: &mut Commands,
) {
    let id = person.tool;
    let assets = store.accessory(ShopItem::Tool, id);
    if let Some(assets) = assets {
        if let Some(tool) = &mut state.tool_visual
            && tool.id == id
            && commands.get_entity(tool.visual).is_ok()
        {
            update_accessory(tool, assets, mats, commands);
            return;
        }
        despawn_tool(state, commands);
        let Some(arm_index) = AvatarLimbKind::ALL
            .iter()
            .position(|kind| *kind == AvatarLimbKind::LeftArm)
        else {
            return;
        };
        let arm = rig.limbs[arm_index];
        if commands.get_entity(arm).is_err() {
            return;
        }
        let held_position = AvatarLimbKind::LeftArm.pivot() + TOOL_ARM_POSE_OFFSET;
        let grip_rotation = Quat::from_rotation_x(-TOOL_ARM_POSE.x);
        let grip = Transform::from_translation(
            grip_rotation * (Vec3::Z * TOOL_FORWARD_SHIFT - held_position),
        )
        .with_rotation(grip_rotation);
        let instance = commands
            .spawn((
                Name::new(format!("Tool{id}")),
                grip,
                Visibility::Inherited,
                ChildOf(arm),
            ))
            .id();
        let visual = commands
            .spawn((
                assets.components(mats),
                Transform::default(),
                Visibility::Inherited,
                ChildOf(instance),
            ))
            .id();
        state.tool = Some(instance);
        state.tool_visual = Some(WornAccessory { id, visual, assets });
    } else {
        despawn_tool(state, commands);
    }
}

fn despawn_tool(state: &mut AvatarVisualState, commands: &mut Commands) {
    if let Some(tool) = state.tool.take() {
        commands.entity(tool).try_despawn();
    }
    state.tool_visual = None;
}
