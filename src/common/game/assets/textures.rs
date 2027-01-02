use super::caches::*;
use super::components::{Mesh as MeshInstance, Texture, TexturePixels};
use crate::common::game::bricks::components::Brick;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::{HashMap, HashSet};

#[derive(Component, Clone, PartialEq, Eq)]
pub(crate) struct SurfaceTexture {
    pub image: Handle<Image>,
    pub has_alpha: bool,
}

impl SurfaceTexture {
    pub fn apply(&self, material: &mut StandardMaterial) {
        material.base_color_texture = Some(self.image.clone());
        if self.has_alpha && material.alpha_mode == AlphaMode::Opaque {
            material.alpha_mode = AlphaMode::Blend;
        }
    }
}

fn texture_source(
    children: &Children,
    textures: &Query<(&Texture, Option<&TexturePixels>)>,
    mesh: Option<&MeshInstance>,
) -> Option<(Entity, Texture)> {
    children
        .iter()
        .filter_map(|entity| {
            let (texture, pixels) = textures.get(entity).ok()?;
            if texture.asset_id == 0 && pixels.is_none() {
                return None;
            }
            let default_sidecar =
                !texture.is_decal && mesh.is_some_and(|mesh| mesh.asset_id == texture.asset_id);
            Some(((pixels.is_some(), !default_sidecar), entity, *texture))
        })
        .max_by_key(|(priority, _, _)| *priority)
        .map(|(_, entity, texture)| (entity, texture))
}

pub(crate) fn resolve_surface_textures(
    mut commands: Commands,
    surfaces: Query<
        (
            Entity,
            Option<&Children>,
            Option<&MeshInstance>,
            Has<Brick>,
            Option<&SurfaceTexture>,
        ),
        Or<(
            (With<Children>, Or<(With<Brick>, With<MeshInstance>)>),
            With<SurfaceTexture>,
        )>,
    >,
    textures: Query<(&Texture, Option<&TexturePixels>)>,
    image_cache: Res<ImageAssetCache>,
    mesh_texture_cache: Res<MeshTextureCache>,
    mut image_assets: ResMut<Assets<Image>>,
    statuses: Option<Res<super::status::AssetStatusCache>>,
    mut pixel_images: Local<HashMap<Entity, (TexturePixels, Handle<Image>)>>,
    mut used_pixels: Local<HashSet<Entity>>,
) {
    used_pixels.clear();
    for (surface, children, mesh, is_brick, current) in &surfaces {
        let handle = children
            .filter(|_| is_brick || mesh.is_some())
            .and_then(|children| texture_source(children, &textures, mesh))
            .and_then(|(entity, texture)| {
                if let Ok((_, Some(pixels))) = textures.get(entity) {
                    if !pixels.is_valid() {
                        return None;
                    }
                    used_pixels.insert(entity);
                    let (cached, handle) = pixel_images
                        .entry(entity)
                        .or_insert_with(|| (pixels.clone(), image_assets.add(pixel_image(pixels))));
                    if cached != pixels {
                        *cached = pixels.clone();
                        *handle = image_assets.add(pixel_image(pixels));
                    }
                    return Some(handle.clone());
                }
                if texture.is_decal {
                    if statuses.as_ref().is_some_and(|statuses| statuses.is_unavailable(texture.asset_id)) {
                        return None;
                    }
                    image_cache.images.get(&texture.asset_id).cloned()
                } else {
                    mesh_texture_cache
                        .sidecars
                        .get(&texture.asset_id)
                        .cloned()
                        .flatten()
                }
            });
        match (handle, current) {
            (Some(handle), current) if current.is_none_or(|current| current.image != handle) => {
                let has_alpha = image_assets.get(&handle).is_some_and(image_has_alpha);
                commands.entity(surface).try_insert(SurfaceTexture {
                    image: handle,
                    has_alpha,
                });
            }
            (None, Some(_)) => {
                commands.entity(surface).try_remove::<SurfaceTexture>();
            }
            _ => {}
        }
    }
    pixel_images.retain(|entity, _| used_pixels.contains(entity));
}

fn image_has_alpha(image: &Image) -> bool {
    match image.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => image
            .data
            .as_ref()
            .is_some_and(|data| data.chunks_exact(4).any(|pixel| pixel[3] < 255)),
        TextureFormat::Rgba16Unorm | TextureFormat::Rgba16Uint => image
            .data
            .as_ref()
            .is_some_and(|data| data.chunks_exact(8).any(|pixel| pixel[6..8] != [255, 255])),
        _ => false,
    }
}

fn pixel_image(pixels: &TexturePixels) -> Image {
    Image::new(
        Extent3d {
            width: u32::from(pixels.width),
            height: u32::from(pixels.height),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.rgba.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub(crate) fn fetch_missing_textures(
    textures: Query<(&Texture, &ChildOf), Without<TexturePixels>>,
    surfaces: Query<(), Or<(With<Brick>, With<MeshInstance>)>>,
    image_cache: Res<ImageAssetCache>,
    mesh_texture_cache: Res<MeshTextureCache>,
    mut pending_images: ResMut<PendingImageFetches>,
    mut pending_sidecars: ResMut<PendingMeshTextureFetches>,
    mut pool: ResMut<super::fetch::AssetFetchPool>,
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
) {
    use super::fetch::AssetKind;
    let user_ukey = current_user_ukey(auth_store, client_ukey);
    for (texture, child_of) in &textures {
        let asset_id = texture.asset_id;
        if asset_id == 0 || !surfaces.contains(child_of.parent()) {
            continue;
        }
        if texture.is_decal {
            super::images::request_image(
                asset_id,
                &image_cache,
                &mut pending_images,
                &mut pool,
                user_ukey.clone(),
            );
        } else if !mesh_texture_cache.sidecars.contains_key(&asset_id)
            && !pending_sidecars.0.contains(&asset_id)
        {
            pool.ensure_started();
            if pool.submit_kind(asset_id, AssetKind::MeshTexture, user_ukey.clone()) {
                pending_sidecars.0.insert(asset_id);
            }
        }
    }
}

#[derive(Component)]
pub(crate) struct AppliedSurfaceMaterial(Handle<StandardMaterial>);

pub(crate) fn apply_texture_overrides(
    mut commands: Commands,
    meshes: Query<
        (
            Entity,
            &MeshInstance,
            Option<&SurfaceTexture>,
            &MeshMaterial3d<StandardMaterial>,
            Option<&AppliedSurfaceMaterial>,
        ),
        Or<(With<SurfaceTexture>, With<AppliedSurfaceMaterial>)>,
    >,
    mesh_cache: Res<MeshAssetCache>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut overrides: Local<
        HashMap<(AssetId<StandardMaterial>, AssetId<Image>), Handle<StandardMaterial>>,
    >,
    mut used: Local<HashSet<(AssetId<StandardMaterial>, AssetId<Image>)>>,
) {
    used.clear();
    for (entity, mesh, texture, current, previous) in &meshes {
        let Some(base) = mesh_cache.materials.get(&(mesh.asset_id, mesh.normalize)) else {
            continue;
        };
        let target = texture.and_then(|texture| {
            let key = (base.id(), texture.image.id());
            used.insert(key);
            if let Some(handle) = overrides.get(&key) {
                return Some(handle.clone());
            }
            let mut material = materials.get(base)?.clone();
            texture.apply(&mut material);
            let handle = materials.add(material);
            overrides.insert(key, handle.clone());
            Some(handle)
        });
        if let Some(target) = target {
            if current.0 != target || previous.is_none_or(|previous| previous.0 != target) {
                commands.entity(entity).try_insert((
                    MeshMaterial3d(target.clone()),
                    AppliedSurfaceMaterial(target),
                ));
            }
        } else if let Some(previous) = previous {
            let mut entity = commands.entity(entity);
            entity.try_remove::<AppliedSurfaceMaterial>();
            if current.0 == previous.0 {
                entity.try_insert(MeshMaterial3d(base.clone()));
            }
        }
    }
    overrides.retain(|key, _| used.contains(key));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_override_moves_between_surfaces_and_releases_on_delete() {
        let mut app = App::new();
        app.init_resource::<ImageAssetCache>()
            .init_resource::<MeshTextureCache>()
            .init_resource::<Assets<Image>>()
            .add_systems(Update, resolve_surface_textures);

        let world = app.world_mut();
        let brick = world.spawn(Brick).id();
        let mesh = world
            .spawn(MeshInstance {
                asset_id: 7,
                normalize: false,
            })
            .id();
        let sidecar = world.resource_mut::<Assets<Image>>().add(Image::default());
        world
            .resource_mut::<MeshTextureCache>()
            .sidecars
            .insert(7, Some(sidecar.clone()));
        world.spawn((
            Texture {
                asset_id: 7,
                is_decal: false,
            },
            ChildOf(mesh),
        ));
        let script_texture = world
            .spawn((
                Texture::default(),
                TexturePixels {
                    width: 1,
                    height: 1,
                    rgba: vec![255, 0, 0, 128],
                },
                ChildOf(brick),
            ))
            .id();
        app.update();

        let original = app.world().get::<SurfaceTexture>(brick).unwrap().clone();
        assert!(original.has_alpha);
        assert_eq!(
            app.world().get::<SurfaceTexture>(mesh).unwrap().image,
            sidecar
        );

        app.world_mut().entity_mut(script_texture).insert((
            ChildOf(mesh),
            TexturePixels {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 255, 255],
            },
        ));
        app.update();
        assert!(app.world().get::<SurfaceTexture>(brick).is_none());
        let updated = app.world().get::<SurfaceTexture>(mesh).unwrap();
        assert!(!updated.has_alpha);
        assert_ne!(updated.image, original.image);
        assert_ne!(updated.image, sidecar);

        app.world_mut().despawn(script_texture);
        app.update();
        assert_eq!(
            app.world().get::<SurfaceTexture>(mesh).unwrap().image,
            sidecar
        );
    }
}
