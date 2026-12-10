use super::caches::*;
use super::images::*;
use super::meshes::*;
use super::textures::*;
use bevy::prelude::*;

pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<super::components::Image>()
            .register_type::<super::components::ImageFace>()
            .register_type::<super::components::Mesh>()
            .register_type::<super::components::Texture>()
            .register_type::<super::components::Sound>()
            .init_resource::<ImageAssetCache>()
            .init_resource::<PendingImageFetches>()
            .init_resource::<MeshAssetCache>()
            .init_resource::<PendingMeshFetches>()
            .init_resource::<PendingMeshTextureFetches>()
            .init_resource::<MeshTextureCache>()
            .init_resource::<super::sounds::SoundAssetCache>()
            .init_resource::<super::sounds::PendingSoundFetches>()
            .init_resource::<super::fetch::AssetFetchPool>()
            .init_resource::<super::status::AssetStatusCache>()
            .init_resource::<super::status::PendingStatusFetches>()
            .init_resource::<super::status::StatusRequestDebounce>()
            .init_resource::<super::status::AssetStatusPool>();

        if !app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.init_asset::<StandardMaterial>();
            app.init_asset::<bevy::image::Image>();
        }

        app.add_systems(
            Update,
            (
                fetch_missing_meshes,
                apply_fetched_assets,
                apply_cached_meshes,
                unload_unused_meshes,
            )
                .chain(),
        );
        app.add_systems(
            Update,
            (
                super::sounds::fetch_missing_sounds,
                super::status::request_missing_statuses,
                super::status::poll_status_results,
            ),
        );

        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.insert_resource(RenderMeshAssets).add_systems(
                Update,
                (
                    setup_image_meshes,
                    fetch_missing_images,
                    apply_cached_image_materials,
                    update_image_visuals,
                    fetch_missing_textures,
                    (unload_unused_images, resolve_surface_textures, apply_texture_overrides)
                        .chain()
                        .after(unload_unused_meshes),
                ),
            );
        }
    }
}
