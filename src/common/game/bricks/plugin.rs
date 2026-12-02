use super::components;
use super::data;
use super::material::{
    BrickMaterialCache, WorkspaceShowStuds, configure_surface_samplers, merge_surface_maps,
    prepare_albedo_maps, setup_surfaces, sync_transparent_brick_shadow_receive,
};
use super::mesh::update_brick_meshes_on_shape_change;
use super::studs;
use super::visibility::optimize_brick_visibility;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{ExtendedMaterial, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};

pub struct BricksPlugin;

impl Plugin for BricksPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<components::BrickPhysics>()
            .register_type::<components::Brick>()
            .register_type::<components::BrickShapeComponent>()
            .register_type::<components::BrickColor>()
            .register_type::<components::BrickStuds>()
            .register_type::<components::BrickMaterial>()
            .init_resource::<data::BrickSpawnerCount>()
            .init_resource::<BrickMaterialCache>()
            .init_resource::<WorkspaceShowStuds>();

        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.add_plugins(MaterialPlugin::<
                ExtendedMaterial<StandardMaterial, studs::StudsExtension>,
            >::default())
                .add_plugins(MaterialPlugin::<
                    ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>,
                >::default())
                .add_systems(Startup, (studs::setup_studs, setup_surfaces))
                .add_systems(
                    Update,
                    (
                        studs::configure_studs_samplers,
                        prepare_albedo_maps,
                        configure_surface_samplers,
                        merge_surface_maps,
                        update_brick_meshes_on_shape_change,
                        optimize_brick_visibility,
                        sync_transparent_brick_shadow_receive,
                    ),
                );
        }
    }
}
