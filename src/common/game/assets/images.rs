use super::caches::*;
use super::components::ImageFace;
use super::fetch::FetchedAsset;
use super::meshes::{PreparedMesh, build_mesh_material};
use crate::common::game::bricks::components::{Brick, BrickShape, BrickShapeComponent};
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::prelude::*;
use std::collections::HashSet;
use bevy::render::mesh::{Indices, PrimitiveTopology};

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
        request_image(image.asset_id, &cache, &mut pending, &mut pool, user_ukey.clone());
    }
}

pub(crate) fn request_image(
    asset_id: u32,
    cache: &ImageAssetCache,
    pending: &mut PendingImageFetches,
    pool: &mut super::fetch::AssetFetchPool,
    user_ukey: Option<String>,
) {
    if asset_id == 0 || cache.images.contains_key(&asset_id) || pending.0.contains(&asset_id) {
        return;
    }
    pool.ensure_started();
    if pool.submit(asset_id, user_ukey) {
        pending.0.insert(asset_id);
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
    mesh_entities: Query<&super::components::Mesh>,
    render_meshes: Option<Res<RenderMeshAssets>>,
    mut sound_params: super::sounds::SoundApplyParams,
) {
    for (asset_id, kind, result) in pool.drain_results() {
        match kind {
            super::fetch::AssetKind::Image => {
                pending_images.0.remove(&asset_id);
                match result {
                    Ok(FetchedAsset::Bytes(bytes)) => {
                        let Some(image_handle) = decode_image_asset(&bytes, &mut image_assets)
                        else {
                            warn!("Asset {asset_id}: failed to decode image bytes");
                            pool.record_failure(asset_id, kind);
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
                        pool.clear_failure(asset_id, kind);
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
                    Ok(FetchedAsset::Mesh(_)) => unreachable!(),
                    Err(e) => warn!("Asset {asset_id}: image fetch failed: {e}"),
                }
            }
            super::fetch::AssetKind::Mesh => {
                pending_meshes.0.remove(&asset_id);
                if !mesh_entities.iter().any(|mesh| mesh.asset_id == asset_id) {
                    pool.clear_failure(asset_id, kind);
                    continue;
                }
                let prepared = match result {
                    Ok(FetchedAsset::Mesh(prepared)) => *prepared,
                    Ok(FetchedAsset::Bytes(_)) => unreachable!(),
                    Err(e) => {
                        warn!("Asset {asset_id}: mesh load failed: {e}");
                        continue;
                    }
                };
                let PreparedMesh {
                    loaded,
                    normalized,
                    meta,
                    colliders,
                } = prepared;
                for (normalize, colliders) in [false, true].into_iter().zip(colliders) {
                    if let Some((collider, dynamic_collider)) = colliders {
                        mesh_cache.colliders.insert((asset_id, normalize), collider);
                        mesh_cache
                            .dynamic_colliders
                            .insert((asset_id, normalize), dynamic_collider);
                    } else {
                        warn!(
                            "Asset {asset_id}: no usable collision geometry (normalize={normalize})"
                        );
                    }
                }
                if render_meshes.is_some() {
                    let material = build_mesh_material(&loaded, &mut image_assets, &mut materials);
                    for (normalize, data) in [(false, loaded.mesh), (true, normalized)] {
                        mesh_cache
                            .meshes
                            .insert((asset_id, normalize), meshes.add(data.into_bevy_mesh()));
                        mesh_cache
                            .materials
                            .insert((asset_id, normalize), material.clone());
                    }
                }
                mesh_cache.meta.insert(asset_id, meta);
                pool.clear_failure(asset_id, kind);
                info!("Asset {asset_id}: loaded mesh");
            }
            super::fetch::AssetKind::MeshTexture => {
                pending_mesh_textures.0.remove(&asset_id);
                let decoded = match result {
                    Ok(FetchedAsset::Bytes(bytes)) => {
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
                    Ok(FetchedAsset::Mesh(_)) => unreachable!(),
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
                    Ok(FetchedAsset::Bytes(bytes)) => {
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
                    Ok(FetchedAsset::Mesh(_)) => unreachable!(),
                    Err(e) => warn!("Asset {asset_id}: sound fetch failed: {e}"),
                }
            }
        }
    }
}

pub(crate) fn unload_unused_images(
    images: Query<&super::components::Image>,
    textures: Query<(&super::components::Texture, &ChildOf), Without<super::components::TexturePixels>>,
    surfaces: Query<(), Or<(With<Brick>, With<super::components::Mesh>)>>,
    detector: Option<Res<crate::client::detectors::DetectorCursor>>,
    mut cache: ResMut<ImageAssetCache>,
    mut active: Local<HashSet<u32>>,
) {
    active.clear();
    active.extend(images.iter().map(|image| image.asset_id));
    active.extend(detector.and_then(|detector| detector.asset));
    active.extend(textures.iter().filter_map(|(texture, parent)| {
        (texture.is_decal && surfaces.contains(parent.parent())).then_some(texture.asset_id)
    }));
    cache.images.retain(|id, _| active.contains(id));
    cache.materials.retain(|id, _| *id == 0 || active.contains(id));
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

pub(crate) fn decode_image_asset(
    bytes: &[u8],
    images: &mut Assets<Image>,
) -> Option<Handle<Image>> {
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
    ), Without<crate::scripting::ecs::DetachedInstance>>,
    parents: Query<&BrickShapeComponent, (With<Brick>, Without<super::components::Image>)>,
) {
    for (image, child_of, mut transform, mut visibility) in &mut images {
        let parent_shape = child_of.and_then(|child_of| parents.get(child_of.parent()).ok());
        let want_visibility =
            if parent_shape.is_some_and(|parent_shape| parent_shape.shape != BrickShape::Block) {
                Visibility::Hidden
            } else {
                Visibility::Inherited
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
                BLOCK_MESH_HALF_EXTENTS.z * 2.0,
                BLOCK_MESH_HALF_EXTENTS.y * 2.0,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::game::assets::components::Image as ImageAsset;
    use crate::common::game::bricks::data::{BrickData, spawn_from_data};
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn decals_snap_back_to_the_selected_face_and_free_images_keep_their_transform() {
        let mut app = App::new();
        app.add_systems(Update, update_image_visuals);
        let world = app.world_mut();
        let block = world
            .spawn((Brick, BrickShapeComponent::default(), Transform::default()))
            .id();
        let decal = world
            .run_system_once(move |mut commands: Commands| {
                spawn_from_data(&mut commands, &BrickData::decal(block))
            })
            .unwrap();
        assert_eq!(world.get::<ImageAsset>(decal).unwrap().face, Some(ImageFace::Front));
        assert_eq!(world.get::<ChildOf>(decal).unwrap().parent(), block);
        let free_transform = Transform::from_xyz(1.0, 2.0, 3.0).with_scale(Vec3::splat(2.0));
        let free = world.spawn((ImageAsset::default(), free_transform)).id();
        app.update();

        let expected = *app.world().get::<Transform>(decal).unwrap();
        assert_eq!(expected.translation.z, BLOCK_MESH_HALF_EXTENTS.z + FACE_OFFSET);
        *app.world_mut().get_mut::<Transform>(decal).unwrap() = free_transform;
        app.update();
        assert_eq!(app.world().get::<Transform>(decal), Some(&expected));
        assert_eq!(app.world().get::<Transform>(free), Some(&free_transform));
    }
}
