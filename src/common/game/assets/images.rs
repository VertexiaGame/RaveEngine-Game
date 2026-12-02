use super::caches::*;
use super::meshes::{apply_mesh_natural_transform, build_mesh_collider, build_mesh_material};
use std::collections::{HashMap, HashSet};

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
use super::components::ImageFace;
use super::meshdata::{
    LoadedMeshAsset, LoadedMeshData, build_bevy_mesh, mesh_bounds, normalize_mesh_data,
};

pub(crate) fn plane_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.5, 0.5, 0.0],
        ],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

pub(crate) fn setup_image_meshes(
    mut commands: Commands,
    mut cache: ResMut<ImageAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    images: Query<Entity, (With<super::components::Image>, Without<Mesh3d>)>,
) {
    if cache.plane_mesh.is_none() {
        cache.plane_mesh = Some(meshes.add(plane_mesh()));
    }
    if !cache.materials.contains_key(&0) {
        cache.materials.insert(
            0,
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                perceptual_roughness: 1.0,
                double_sided: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            }),
        );
    }
    let Some(handle) = cache.plane_mesh.clone() else {
        return;
    };
    for entity in &images {
        commands.entity(entity).insert(Mesh3d(handle.clone()));
    }
}

pub(crate) fn fetch_missing_images(
    images: Query<&super::components::Image>,
    cache: Res<ImageAssetCache>,
    mut pending: ResMut<PendingImageFetches>,
    mut pool: ResMut<super::fetch::AssetFetchPool>,
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
) {
    let user_ukey = current_user_ukey(auth_store, client_ukey);
    for image in &images {
        let asset_id = image.asset_id;
        if asset_id == 0 || cache.images.contains_key(&asset_id) || pending.0.contains(&asset_id) {
            continue;
        }
        pool.ensure_started();
        if pool.submit(asset_id, user_ukey.clone()) {
            pending.0.insert(asset_id);
        }
    }
}

pub(crate) fn apply_fetched_assets(
    mut commands: Commands,
    pool: Res<super::fetch::AssetFetchPool>,
    mut pending_images: ResMut<PendingImageFetches>,
    mut pending_meshes: ResMut<PendingMeshFetches>,
    mut pending_mesh_textures: ResMut<PendingMeshTextureFetches>,
    mut image_cache: ResMut<ImageAssetCache>,
    mut mesh_cache: ResMut<MeshAssetCache>,
    mut mesh_texture_cache: ResMut<MeshTextureCache>,
    mut image_assets: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    images: Query<(Entity, &super::components::Image)>,
    mesh_entities: Query<(Entity, &super::components::Mesh)>,
    mut transforms: Query<&mut Transform>,
    mut sound_params: super::sounds::SoundApplyParams,
) {
    for (asset_id, kind, result) in pool.drain_results() {
        match kind {
            super::fetch::AssetKind::Image => {
                pending_images.0.remove(&asset_id);
                match result {
                    Ok(bytes) => {
                        let Some(image_handle) = decode_image_asset(&bytes, &mut image_assets)
                        else {
                            warn!("Asset {asset_id}: failed to decode image bytes");
                            continue;
                        };
                        let material = materials.add(StandardMaterial {
                            base_color: Color::WHITE,
                            base_color_texture: Some(image_handle.clone()),
                            perceptual_roughness: 1.0,
                            double_sided: true,
                            alpha_mode: AlphaMode::Blend,
                            ..default()
                        });
                        info!("Asset {asset_id}: loaded image");
                        image_cache.images.insert(asset_id, image_handle);
                        image_cache.materials.insert(asset_id, material.clone());
                        for (entity, image) in &images {
                            if image.asset_id == asset_id {
                                commands
                                    .entity(entity)
                                    .insert(MeshMaterial3d(material.clone()));
                            }
                        }
                    }
                    Err(e) => warn!("Asset {asset_id}: image fetch failed: {e}"),
                }
            }
            super::fetch::AssetKind::Mesh => {
                pending_meshes.0.remove(&asset_id);
                let loaded: Option<LoadedMeshAsset> = match result {
                    Ok(bytes) => {
                        let is_glb = bytes.len() >= 4 && bytes[0..4] == *b"glTF";
                        if is_glb {
                            match super::meshdata::load_glb(&bytes) {
                                Ok(loaded) => Some(loaded),
                                Err(e) => {
                                    warn!("Asset {asset_id}: glb load failed: {e}");
                                    None
                                }
                            }
                        } else {
                            match super::meshdata::load_obj(&bytes) {
                                Ok(mesh) => Some(LoadedMeshAsset {
                                    size: mesh_bounds(&mesh),
                                    rotation: Quat::IDENTITY,
                                    mesh,
                                    base_color: [0.8, 0.8, 0.8, 1.0],
                                    texture_bytes: None,
                                    double_sided: true,
                                    alpha_mode: 0,
                                }),
                                Err(e) => {
                                    warn!("Asset {asset_id}: obj load failed: {e}");
                                    None
                                }
                            }
                        }
                    }
                    Err(e) => {
                        warn!("Asset {asset_id}: mesh fetch failed: {e}");
                        continue;
                    }
                };
                let Some(loaded) = loaded else {
                    pool.record_failure(asset_id, kind);
                    continue;
                };
                pool.clear_failure(asset_id, kind);
                let mut normalized = loaded.mesh.clone();
                normalize_mesh_data(&mut normalized);
                let normalized_bounds = mesh_bounds(&normalized);
                let mesh_handle = meshes.add(build_bevy_mesh(&loaded.mesh));
                let normalized_handle = meshes.add(build_bevy_mesh(&normalized));
                let material = build_mesh_material(&loaded, &mut image_assets, &mut materials);
                info!("Asset {asset_id}: loaded mesh");
                mesh_cache
                    .meshes
                    .insert((asset_id, false), mesh_handle.clone());
                mesh_cache
                    .meshes
                    .insert((asset_id, true), normalized_handle.clone());
                mesh_cache
                    .materials
                    .insert((asset_id, false), material.clone());
                mesh_cache
                    .materials
                    .insert((asset_id, true), material.clone());
                if let Some(collider) = build_mesh_collider(&loaded.mesh) {
                    mesh_cache.colliders.insert((asset_id, false), collider);
                } else {
                    warn!("Asset {asset_id}: no usable collision geometry in raw model");
                }
                if let Some(collider) = build_mesh_collider(&normalized) {
                    mesh_cache.colliders.insert((asset_id, true), collider);
                } else {
                    warn!("Asset {asset_id}: no usable collision geometry in normalized model");
                }
                mesh_cache.meta.insert(
                    asset_id,
                    MeshAssetMeta {
                        size_studs: (loaded.size / 0.28).max(Vec3::splat(0.001)),
                        normalized_size_studs: (normalized_bounds / 0.28).max(Vec3::splat(0.001)),
                        rotation: loaded.rotation,
                    },
                );
                let meta = mesh_cache.meta.get(&asset_id).cloned();
                for (entity, mesh_comp) in &mesh_entities {
                    if mesh_comp.asset_id == asset_id {
                        let handle = if mesh_comp.normalize {
                            normalized_handle.clone()
                        } else {
                            mesh_handle.clone()
                        };
                        commands
                            .entity(entity)
                            .insert((Mesh3d(handle), MeshMaterial3d(material.clone())));
                        if let Some(meta) = &meta {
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
            super::fetch::AssetKind::MeshTexture => {
                pending_mesh_textures.0.remove(&asset_id);
                let decoded = match result {
                    Ok(bytes) => {
                        if bytes.is_empty() {
                            info!("Asset {asset_id}: no uploaded texture");
                            None
                        } else {
                            match decode_image_asset(&bytes, &mut image_assets) {
                                Some(handle) => Some(handle),
                                None => {
                                    warn!("Asset {asset_id}: failed to decode texture bytes");
                                    pool.record_failure(asset_id, kind);
                                    continue;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        warn!("Asset {asset_id}: texture fetch failed: {e}");
                        continue;
                    }
                };
                pool.clear_failure(asset_id, kind);
                mesh_texture_cache.sidecars.insert(asset_id, decoded);
            }
            super::fetch::AssetKind::Sound => {
                sound_params.pending.0.remove(&asset_id);
                match result {
                    Ok(bytes) => {
                        if let Some(ref mut audio) = sound_params.audio {
                            if !super::sounds::cache_sound_bytes(
                                &mut sound_params.cache,
                                audio,
                                asset_id,
                                &bytes,
                            ) {
                                warn!("Asset {asset_id}: sound bytes rejected");
                            }
                        }
                    }
                    Err(e) => warn!("Asset {asset_id}: sound fetch failed: {e}"),
                }
            }
        }
    }
}

pub(crate) fn apply_cached_image_materials(
    mut commands: Commands,
    cache: Res<ImageAssetCache>,
    images: Query<
        (Entity, &super::components::Image),
        (With<Mesh3d>, Without<MeshMaterial3d<StandardMaterial>>),
    >,
) {
    for (entity, image) in &images {
        if let Some(material) = cache.materials.get(&image.asset_id) {
            commands
                .entity(entity)
                .insert(MeshMaterial3d(material.clone()));
        }
    }
}

pub(crate) fn decode_image_asset(bytes: &[u8], images: &mut Assets<Image>) -> Option<Handle<Image>> {
    let mut image = Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::all(),
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .ok();
    if image.is_none() {
        image = Image::from_buffer(
            bytes,
            ImageType::Extension("jpg"),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .ok();
    }
    if image.is_none() {
        image = Image::from_buffer(
            bytes,
            ImageType::Extension("webp"),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .ok();
    }
    if image.is_none() {
        image = Image::from_buffer(
            bytes,
            ImageType::Extension("gif"),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .ok();
    }
    let mut final_image = image?;

    let format = final_image.texture_descriptor.format;
    if (format == TextureFormat::Rgba8UnormSrgb || format == TextureFormat::Rgba8Unorm)
        && let Some(ref mut data) = final_image.data
    {
        for chunk in data.chunks_exact_mut(4) {
            let a = chunk[3] as f32 / 255.0;
            chunk[0] = (chunk[0] as f32 * a) as u8;
            chunk[1] = (chunk[1] as f32 * a) as u8;
            chunk[2] = (chunk[2] as f32 * a) as u8;
        }
    }

    final_image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });

    Some(images.add(final_image))
}

pub(crate) fn face_normal(face: ImageFace) -> Vec3 {
    match face {
        ImageFace::Top => Vec3::Y,
        ImageFace::Bottom => Vec3::NEG_Y,
        ImageFace::Left => Vec3::NEG_X,
        ImageFace::Right => Vec3::X,
        ImageFace::Front => Vec3::Z,
        ImageFace::Back => Vec3::NEG_Z,
    }
}

pub(crate) fn update_image_visuals(
    mut images: Query<(
        &super::components::Image,
        Option<&ChildOf>,
        &mut Transform,
        Option<&mut Visibility>,
    )>,
    parents: Query<&BrickShapeComponent, (With<Brick>, Without<super::components::Image>)>,
) {
    for (image, child_of, mut transform, mut visibility) in &mut images {
        let parent_shape = child_of.and_then(|child_of| parents.get(child_of.parent()).ok());
        let want_visibility = if parent_shape
            .is_some_and(|parent_shape| parent_shape.shape != BrickShape::Block)
        {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        if let Some(visibility) = visibility.as_deref_mut()
            && *visibility != want_visibility
        {
            *visibility = want_visibility;
        }
        let Some(parent_shape) = parent_shape else {
            continue;
        };
        if parent_shape.shape != BrickShape::Block {
            continue;
        }

        let normal = face_normal(image.face.unwrap_or(ImageFace::Front));
        let (half_extent, width, height) = if normal.x != 0.0 {
            (
                BLOCK_MESH_HALF_EXTENTS.x,
                BLOCK_MESH_HALF_EXTENTS.y * 2.0,
                BLOCK_MESH_HALF_EXTENTS.z * 2.0,
            )
        } else if normal.y != 0.0 {
            (
                BLOCK_MESH_HALF_EXTENTS.y,
                BLOCK_MESH_HALF_EXTENTS.x * 2.0,
                BLOCK_MESH_HALF_EXTENTS.z * 2.0,
            )
        } else {
            (
                BLOCK_MESH_HALF_EXTENTS.z,
                BLOCK_MESH_HALF_EXTENTS.x * 2.0,
                BLOCK_MESH_HALF_EXTENTS.y * 2.0,
            )
        };
        let want_translation = normal * half_extent + normal * FACE_OFFSET;
        let want_rotation = Quat::from_rotation_arc(Vec3::Z, normal);
        let want_scale = Vec3::new(
            (width - FACE_INSET * 2.0).max(0.01),
            (height - FACE_INSET * 2.0).max(0.01),
            OVERLAY_THICKNESS,
        );
        if transform.translation != want_translation {
            transform.translation = want_translation;
        }
        if transform.rotation != want_rotation {
            transform.rotation = want_rotation;
        }
        if transform.scale != want_scale {
            transform.scale = want_scale;
        }
    }
}
