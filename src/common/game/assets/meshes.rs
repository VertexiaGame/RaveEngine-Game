use super::caches::*;
use super::images::decode_image_asset;
use std::collections::{HashMap, HashSet};

use super::components::ImageFace;
use super::meshdata::{
    LoadedMeshAsset, LoadedMeshData, build_bevy_mesh, mesh_bounds, normalize_mesh_data,
};
use crate::common::game::bricks::components::{Brick, BrickShape, BrickShapeComponent};
use avian3d::prelude::{Collider, TrimeshFlags};
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::log::{info, warn};
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::TextureFormat;

pub(crate) fn build_mesh_material(
    loaded: &LoadedMeshAsset,
    image_assets: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    let mut material = StandardMaterial {
        base_color: Color::linear_rgba(
            loaded.base_color[0],
            loaded.base_color[1],
            loaded.base_color[2],
            loaded.base_color[3],
        ),
        perceptual_roughness: 0.7,
        double_sided: loaded.double_sided,
        ..default()
    };
    if let Some(texture_bytes) = &loaded.texture_bytes {
        if let Some(texture) = decode_image_asset(texture_bytes, image_assets) {
            material.base_color_texture = Some(texture);
        }
    }
    if loaded.base_color[3] < 1.0 {
        material.alpha_mode = AlphaMode::Blend;
    } else {
        match loaded.alpha_mode {
            1 => material.alpha_mode = AlphaMode::Mask(0.5),
            2 => material.alpha_mode = AlphaMode::Blend,
            _ => {}
        }
    }
    materials.add(material)
}

pub(crate) fn fetch_missing_meshes(
    meshes: Query<&super::components::Mesh>,
    cache: Res<MeshAssetCache>,
    mut pending: ResMut<PendingMeshFetches>,
    mut pool: ResMut<super::fetch::AssetFetchPool>,
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
) {
    let user_ukey = current_user_ukey(auth_store, client_ukey);
    for mesh in &meshes {
        let asset_id = mesh.asset_id;
        if asset_id == 0 || pending.0.contains(&asset_id) {
            continue;
        }
        if cache.meshes.contains_key(&(asset_id, mesh.normalize)) {
            continue;
        }
        pool.ensure_started();
        if pool.submit_kind(asset_id, super::fetch::AssetKind::Mesh, user_ukey.clone()) {
            pending.0.insert(asset_id);
        }
    }
}

pub(crate) fn apply_cached_mesh_visuals(
    mut commands: Commands,
    cache: Res<MeshAssetCache>,
    meshes: Query<(Entity, &super::components::Mesh, Option<&Mesh3d>)>,
    mut transforms: Query<&mut Transform>,
) {
    for (entity, mesh_comp, existing) in &meshes {
        let key = (mesh_comp.asset_id, mesh_comp.normalize);
        if mesh_comp.asset_id == 0 {
            continue;
        }
        let (Some(mesh_handle), Some(material)) =
            (cache.meshes.get(&key), cache.materials.get(&key))
        else {
            continue;
        };
        let needs_attach = match existing {
            Some(current) => current.0 != *mesh_handle,
            None => true,
        };
        if needs_attach {
            commands.entity(entity).insert((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(material.clone()),
            ));
            if let Some(meta) = cache.meta.get(&mesh_comp.asset_id) {
                apply_mesh_natural_transform(
                    &mut commands,
                    entity,
                    mesh_comp.normalize,
                    meta,
                    &mut transforms,
                );
            }
        }
    }
}

pub(crate) fn build_mesh_collider(data: &LoadedMeshData) -> Option<Collider> {
    let vertices: Vec<Vec3> = data.positions.iter().map(|p| Vec3::from(*p)).collect();
    if vertices.is_empty() {
        return None;
    }
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for tri in data.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a < vertices.len() && b < vertices.len() && c < vertices.len() {
            let area = (vertices[b] - vertices[a]).cross(vertices[c] - vertices[a]);
            if area.length_squared() > 1e-12 {
                triangles.push([tri[0], tri[1], tri[2]]);
            }
        }
    }
    if triangles.is_empty() {
        return None;
    }
    Collider::try_trimesh_with_config(vertices, triangles, TrimeshFlags::MERGE_DUPLICATE_VERTICES)
        .ok()
}

pub fn has_texture_child(world: &World, mesh_entity: Entity) -> bool {
    world.get::<Children>(mesh_entity).is_some_and(|children| {
        children
            .iter()
            .any(|c| world.get::<super::components::Texture>(c).is_some())
    })
}

pub fn ensure_texture_child(world: &World, commands: &mut Commands, mesh_entity: Entity) -> bool {
    if has_texture_child(world, mesh_entity) {
        return false;
    }
    let asset_id = world
        .get::<super::components::Mesh>(mesh_entity)
        .map(|m| m.asset_id)
        .unwrap_or(0);
    let texture_entity = commands
        .spawn((
            Name::new("Texture"),
            Transform::default(),
            super::components::Texture {
                asset_id,
                is_decal: false,
            },
            lightyear::prelude::Replicate::default(),
        ))
        .id();
    commands.entity(mesh_entity).add_child(texture_entity);
    true
}

pub fn ensure_texture_child_world(world: &mut World, mesh_entity: Entity) -> bool {
    if has_texture_child(world, mesh_entity) {
        return false;
    }
    let asset_id = world
        .get::<super::components::Mesh>(mesh_entity)
        .map(|m| m.asset_id)
        .unwrap_or(0);
    let texture_entity = world
        .spawn((
            Name::new("Texture"),
            Transform::default(),
            super::components::Texture {
                asset_id,
                is_decal: false,
            },
            lightyear::prelude::Replicate::default(),
        ))
        .id();
    world.entity_mut(mesh_entity).add_child(texture_entity);
    true
}

pub fn follow_mesh_id_change(
    world: &mut World,
    mesh_entity: Entity,
    old_asset_id: u32,
    new_asset_id: u32,
) {
    if old_asset_id == new_asset_id {
        return;
    }
    let Some(children) = world.get::<Children>(mesh_entity).map(|c| c.to_vec()) else {
        return;
    };
    for child in children {
        let follows = world
            .get::<super::components::Texture>(child)
            .is_some_and(|texture| !texture.is_decal && texture.asset_id == old_asset_id);
        if follows && let Some(mut texture) = world.get_mut::<super::components::Texture>(child) {
            texture.asset_id = new_asset_id;
        }
    }
}

pub(crate) fn apply_mesh_natural_transform(
    commands: &mut Commands,
    entity: Entity,
    normalize: bool,
    meta: &MeshAssetMeta,
    transforms: &mut Query<&mut Transform>,
) {
    let Ok(transform) = transforms.get_mut(entity) else {
        return;
    };
    let mut new_transform = *transform;
    let mut changed = false;
    if new_transform.scale == Vec3::ONE {
        let scale = if normalize {
            Vec3::splat(0.28)
        } else {
            Vec3::ONE
        };
        new_transform.scale = scale.max(Vec3::splat(0.001));
        changed = true;
    }
    if new_transform.rotation == Quat::IDENTITY && meta.rotation != Quat::IDENTITY {
        new_transform.rotation = meta.rotation;
        changed = true;
    }
    if changed {
        commands.entity(entity).insert(new_transform);
    }
}
