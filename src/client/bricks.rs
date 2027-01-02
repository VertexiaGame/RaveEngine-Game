use crate::common::core::performance::{GraphicsSettings, ViewDistance};
use crate::common::game::bricks::components::{Brick, BrickMaterial, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::material::SurfaceLibrary;
use crate::common::game::bricks::mesh::{
    WorkspaceBevelSettings, brick_render_mesh, brick_render_mesh_key,
};
use crate::common::game::bricks::studs;
use crate::common::game::bricks::studs::{StudsAssets, StudsExtension};
use crate::common::net::components::NetworkTransform;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;

pub(crate) fn on_brick_added(
    trigger: On<Add, Brick>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut studs_materials: ResMut<Assets<ExtendedMaterial<StandardMaterial, StudsExtension>>>,
    mut plain_materials: ResMut<
        Assets<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
    >,
    studs_assets: Res<StudsAssets>,
    name_query: Query<&Name>,
    shape_query: Query<&BrickShapeComponent>,
    transform_query: Query<&Transform>,
    net_transform_query: Query<&NetworkTransform>,
    color_query: Query<&crate::common::game::bricks::components::BrickColor>,
    studs_query: Query<&BrickStuds>,
    material_query: Query<&BrickMaterial>,
    library: Option<Res<SurfaceLibrary>>,
    (workspace_studs, graphics_settings, workspace_bevels): (
        Option<Res<crate::common::game::bricks::WorkspaceShowStuds>>,
        Option<Res<GraphicsSettings>>,
        WorkspaceBevelSettings,
    ),
    mut cache: ResMut<crate::common::game::bricks::BrickMaterialCache>,
) {
    let entity = trigger.entity;
    trace!("Brick added to scene: {:?}", entity);
    let shape_settings = shape_query.get(entity).copied().unwrap_or_default();
    let shape = shape_settings.shape;
    let scale = transform_query
        .get(entity)
        .map(|t| t.scale)
        .or_else(|_| {
            net_transform_query
                .get(entity)
                .map(|n| n.scale)
        })
        .unwrap_or(Vec3::ONE);
    let scale = if scale.is_finite() {
        scale.max(Vec3::splat(0.01))
    } else {
        Vec3::ONE
    };

    let detail = graphics_settings.as_ref().map_or(ViewDistance::High, |settings| settings.view_distance);
    let mesh_key = brick_render_mesh_key(
        shape,
        scale,
        detail,
        workspace_bevels.disable_all() || shape_settings.disable_bevel,
    );
    let mesh_handle = brick_render_mesh(&mut cache, &mut meshes, mesh_key, scale);

    let base_color = if let Ok(brick_color) = color_query.get(entity) {
        brick_color.color
    } else {
        let name_opt = name_query.get(entity).ok().map(|n| n.as_str());
        if name_opt == Some("Baseplate") {
            Color::srgb(0.18, 0.38, 0.18)
        } else {
            Color::srgb(0.84, 0.24, 0.16)
        }
    };

    let show_studs = !crate::common::game::bricks::material::studs_shader_disabled_by_env()
        && studs_query.get(entity).map(|s| s.enabled).unwrap_or(true)
        && workspace_studs.as_ref().map(|w| w.enabled).unwrap_or(true);

    let surface = material_query.get(entity).copied().unwrap_or_default();

    commands.entity(entity).insert((Mesh3d(mesh_handle), mesh_key));
    crate::common::game::bricks::swap_brick_material(
        &mut commands,
        entity,
        show_studs,
        &mut cache,
        &mut studs_materials,
        &mut plain_materials,
        &studs_assets,
        library.as_deref(),
        surface,
        shape,
        base_color,
    );
}

pub(crate) fn on_network_transform_added(
    trigger: On<Add, NetworkTransform>,
    mut commands: Commands,
    query: Query<&NetworkTransform>,
) {
    let entity = trigger.entity;
    let Ok(net_transform) = query.get(entity) else {
        return;
    };
    commands.entity(entity).insert((
        Transform {
            translation: net_transform.translation,
            rotation: net_transform.rotation,
            scale: net_transform.scale,
        },
        GlobalTransform::default(),
        Visibility::Inherited,
    ));
}
