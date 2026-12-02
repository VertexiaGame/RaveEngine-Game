use super::caches::*;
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

pub(crate) fn fetch_missing_textures(
    textures: Query<(Entity, &super::components::Texture, Option<&ChildOf>)>,
    meshes: Query<&super::components::Mesh>,
    image_cache: Res<ImageAssetCache>,
    mesh_texture_cache: Res<MeshTextureCache>,
    mut pending_images: ResMut<PendingImageFetches>,
    mut pending_sidecars: ResMut<PendingMeshTextureFetches>,
    mut pool: ResMut<super::fetch::AssetFetchPool>,
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
) {
    let user_ukey = current_user_ukey(auth_store, client_ukey);
    for (_entity, texture, child_of) in &textures {
        if texture.is_decal {
            let asset_id = texture.asset_id;
            if asset_id == 0
                || image_cache.images.contains_key(&asset_id)
                || pending_images.0.contains(&asset_id)
            {
                continue;
            }
            pool.ensure_started();
            if pool.submit(asset_id, user_ukey.clone()) {
                pending_images.0.insert(asset_id);
            }
        } else {
            let Some(child_of) = child_of else {
                continue;
            };
            let Ok(_parent_mesh) = meshes.get(child_of.parent()) else {
                continue;
            };
            let asset_id = texture.asset_id;
            if asset_id == 0
                || mesh_texture_cache.sidecars.contains_key(&asset_id)
                || pending_sidecars.0.contains(&asset_id)
            {
                continue;
            }
            pool.ensure_started();
            if pool.submit_kind(
                asset_id,
                super::fetch::AssetKind::MeshTexture,
                user_ukey.clone(),
            ) {
                pending_sidecars.0.insert(asset_id);
            }
        }
    }
}

pub(crate) fn apply_texture_overrides(
    mut commands: Commands,
    textures: Query<(Entity, &super::components::Texture, Option<&ChildOf>)>,
    meshes: Query<(
        Entity,
        &super::components::Mesh,
        Option<&MeshMaterial3d<StandardMaterial>>,
    )>,
    image_cache: Res<ImageAssetCache>,
    mesh_cache: Res<MeshAssetCache>,
    mut mesh_texture_cache: ResMut<MeshTextureCache>,
    mut applied: ResMut<AppliedTextureOverrides>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut children_by_parent: Local<HashMap<Entity, Vec<(Entity, super::components::Texture)>>>,
    mut overridden: Local<HashMap<Entity, Handle<StandardMaterial>>>,
    mut stale: Local<Vec<Entity>>,
) {
    children_by_parent.clear();
    overridden.clear();
    stale.clear();

    for (entity, texture, child_of) in &textures {
        if let Some(child_of) = child_of {
            children_by_parent
                .entry(child_of.parent())
                .or_default()
                .push((entity, *texture));
        }
    }

    for (&parent, children) in children_by_parent.iter_mut() {
        children.sort_by_key(|(e, _)| *e);
        let (_, texture) = children[0];
        let Ok((_, mesh_comp, _)) = meshes.get(parent) else {
            continue;
        };
        if mesh_comp.asset_id == 0 {
            continue;
        }
        let Some(default_material) = mesh_cache
            .materials
            .get(&(mesh_comp.asset_id, mesh_comp.normalize))
            .cloned()
        else {
            continue;
        };

        let effective: Option<Option<Handle<Image>>> = if texture.is_decal {
            if texture.asset_id == 0 {
                Some(None)
            } else {
                image_cache.images.get(&texture.asset_id).cloned().map(Some)
            }
        } else {
            mesh_texture_cache.sidecars.get(&texture.asset_id).cloned()
        };
        let Some(effective) = effective else {
            continue;
        };

        let target = match effective {
            Some(tex_handle) => {
                let key = (
                    mesh_comp.asset_id,
                    mesh_comp.normalize,
                    texture.is_decal,
                    texture.asset_id,
                );
                if let Some(existing) = mesh_texture_cache.materials.get(&key) {
                    Some(existing.clone())
                } else if let Some(base) = materials.get(&default_material).cloned() {
                    let mut mat = base;
                    mat.base_color_texture = Some(tex_handle);
                    let handle = materials.add(mat);
                    mesh_texture_cache.materials.insert(key, handle.clone());
                    Some(handle)
                } else {
                    None
                }
            }
            None => None,
        };

        match target {
            Some(handle) => {
                overridden.insert(parent, handle);
            }
            None => {
                if applied.0.remove(&parent).is_some() {
                    commands
                        .entity(parent)
                        .insert(MeshMaterial3d(default_material));
                }
            }
        }
    }

    for (parent, handle) in overridden.iter() {
        let needs_apply = meshes
            .get(*parent)
            .ok()
            .and_then(|(_, _, mat)| mat)
            .is_none_or(|m| m.0 != *handle);
        if needs_apply {
            commands
                .entity(*parent)
                .insert(MeshMaterial3d(handle.clone()));
        }
        applied.0.insert(*parent, handle.clone());
    }

    for parent in applied.0.keys().copied() {
        if !overridden.contains_key(&parent) {
            stale.push(parent);
        }
    }
    for parent in stale.drain(..) {
        let previous = applied.0.remove(&parent);
        let default_material = meshes
            .get(parent)
            .ok()
            .and_then(|(_, mesh_comp, _)| {
                mesh_cache
                    .materials
                    .get(&(mesh_comp.asset_id, mesh_comp.normalize))
            })
            .cloned();
        let Some(default_material) = default_material else {
            continue;
        };
        let needs_restore = previous.is_some_and(|h| {
            meshes
                .get(parent)
                .ok()
                .and_then(|(_, _, m)| m)
                .is_some_and(|m| m.0 == h)
        });
        if needs_restore {
            commands
                .entity(parent)
                .insert(MeshMaterial3d(default_material));
        }
    }
}
