use super::caches::*;
use super::components::{Image as ImageInstance, ImageFace};
use super::fetch::FetchedAsset;
use super::meshes::{PreparedMesh, build_mesh_material};
use crate::common::game::bricks::components::{Brick, BrickShape, BrickShapeComponent};
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::picking::mesh_picking::ray_cast::RayCastBackfaces;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use std::collections::HashSet;

pub(crate) const IMAGE_CORNERS: [Vec3; 4] = [
    Vec3::new(-0.5, -0.5, 0.0),
    Vec3::new(0.5, -0.5, 0.0),
    Vec3::new(0.5, 0.5, 0.0),
    Vec3::new(-0.5, 0.5, 0.0),
];

pub(crate) fn plane_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        IMAGE_CORNERS.map(|corner| corner.to_array()).to_vec(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

fn image_material(texture: Option<Handle<Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: texture,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        alpha_mode: AlphaMode::Blend,
        ..default()
    }
}

pub(crate) fn sync_image_rendering(
    mut commands: Commands,
    mut cache: ResMut<ImageAssetCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    images: Query<
        (
            Entity,
            &ImageInstance,
            Option<&ChildOf>,
            Has<Mesh3d>,
            Option<&MeshMaterial3d<StandardMaterial>>,
        ),
        Without<crate::scripting::ecs::DetachedInstance>,
    >,
    bricks: Query<(), With<Brick>>,
    statuses: Res<super::status::AssetStatusCache>,
) {
    if images.is_empty() {
        return;
    }
    let plane = cache.plane_mesh.get_or_insert_with(|| meshes.add(plane_mesh())).clone();
    let placeholder = cache
        .materials
        .entry(0)
        .or_insert_with(|| materials.add(image_material(None)))
        .clone();
    let empty_decal = cache
        .empty_decal
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::NONE,
                ..image_material(None)
            })
        })
        .clone();
    for (entity, image, parent, has_mesh, current) in &images {
        let is_decal = parent.is_some_and(|parent| bricks.contains(parent.parent()));
        let fallback = if is_decal { &empty_decal } else { &placeholder };
        let material = if image.asset_id == 0 || statuses.is_unavailable(image.asset_id) {
            fallback
        } else {
            cache.materials.get(&image.asset_id).unwrap_or(fallback)
        };
        if !has_mesh {
            commands.entity(entity).try_insert((Mesh3d(plane.clone()), RayCastBackfaces));
        }
        if current.is_none_or(|current| &current.0 != material) {
            commands.entity(entity).try_insert(MeshMaterial3d(material.clone()));
        }
    }
}

pub(crate) fn fetch_missing_images(
    images: Query<&ImageInstance>,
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
                        let material = materials.add(image_material(Some(image_handle.clone())));
                        pool.clear_failure(asset_id, kind);
                        info!("Asset {asset_id}: loaded image");
                        image_cache.images.insert(asset_id, image_handle);
                        image_cache.materials.insert(asset_id, material);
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
    images: Query<&ImageInstance>,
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

pub(crate) fn decode_image_asset(
    bytes: &[u8],
    images: &mut Assets<Image>,
) -> Option<Handle<Image>> {
    let image = ["png", "jpg", "webp", "gif"].into_iter().find_map(|extension| {
        Image::from_buffer(
            bytes,
            ImageType::Extension(extension),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::ClampToEdge,
                address_mode_v: ImageAddressMode::ClampToEdge,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                ..default()
            }),
            RenderAssetUsages::default(),
        )
        .ok()
    })?;

    Some(images.add(image))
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
        &ImageInstance,
        Option<&ChildOf>,
        &mut Transform,
        Option<&mut Visibility>,
    ), Without<crate::scripting::ecs::DetachedInstance>>,
    parents: Query<&BrickShapeComponent, (With<Brick>, Without<ImageInstance>)>,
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
        let want_scale = Vec3::new(width, height, OVERLAY_THICKNESS);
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
    fn images_and_decals_share_materials_and_replace_stale_assets() {
        use super::super::status::{AssetStatus, AssetStatusCache};

        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<ImageAssetCache>()
            .init_resource::<AssetStatusCache>()
            .add_systems(Update, sync_image_rendering);
        let world = app.world_mut();
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(image_material(None));
        world.resource_mut::<ImageAssetCache>().materials.insert(42, material.clone());
        let asset = ImageInstance { asset_id: 42, face: None };
        let image = world.spawn(asset).id();
        let brick = world.spawn(Brick).id();
        let decal = world.spawn((ImageInstance { face: Some(ImageFace::Front), ..asset }, ChildOf(brick))).id();

        let applied = |world: &World, entity| {
            world.get::<MeshMaterial3d<StandardMaterial>>(entity).unwrap().0.clone()
        };
        app.update();
        assert_eq!(applied(app.world(), image), material);
        assert_eq!(applied(app.world(), decal), material);
        assert_eq!(app.world().get::<Mesh3d>(image), app.world().get::<Mesh3d>(decal));
        assert!(app.world().get::<RayCastBackfaces>(image).is_some());

        app.world_mut().get_mut::<ImageInstance>(image).unwrap().asset_id = 43;
        app.world_mut().resource_mut::<AssetStatusCache>().statuses.insert(42, AssetStatus::Rejected);
        app.update();

        let world = app.world();
        let cache = world.resource::<ImageAssetCache>();
        assert_eq!(applied(world, image), cache.materials[&0]);
        assert_eq!(&applied(world, decal), cache.empty_decal.as_ref().unwrap());

        app.world_mut().resource_mut::<AssetStatusCache>().statuses.insert(42, AssetStatus::Approved);
        app.update();
        assert_eq!(applied(app.world(), decal), material);
    }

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

        let size = BLOCK_MESH_HALF_EXTENTS * 2.0;
        for (face, width, height) in [
            (ImageFace::Front, size.x, size.y),
            (ImageFace::Back, size.x, size.y),
            (ImageFace::Top, size.x, size.z),
            (ImageFace::Bottom, size.x, size.z),
            (ImageFace::Left, size.z, size.y),
            (ImageFace::Right, size.z, size.y),
        ] {
            app.world_mut().get_mut::<ImageAsset>(decal).unwrap().face = Some(face);
            app.update();
            let transform = app.world().get::<Transform>(decal).unwrap();
            assert_eq!(transform.scale.truncate(), Vec2::new(width, height), "{face:?}");
        }
    }
}
