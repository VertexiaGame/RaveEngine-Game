use crate::common::game::bricks::components::{Brick, BrickMaterial, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::material::SurfaceLibrary;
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
    workspace_studs: Option<Res<crate::common::game::bricks::WorkspaceShowStuds>>,
    mut cache: ResMut<crate::common::game::bricks::BrickMaterialCache>,
) {
    let entity = trigger.entity;
    trace!("Brick added to scene: {:?}", entity);
    let shape = shape_query
        .get(entity)
        .map(|s| s.shape)
        .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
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

    let mesh_handle = match shape {
        crate::common::game::bricks::components::BrickShape::Block => {
            crate::common::game::bricks::block_mesh_for_scale(&mut cache, &mut meshes, scale)
        }
        crate::common::game::bricks::components::BrickShape::Sphere => {
            if cache.sphere_mesh.is_none() {
                cache.sphere_mesh = Some(meshes.add(crate::common::game::bricks::sphere_brick_mesh()));
            }
            cache.sphere_mesh.clone().unwrap()
        }
        crate::common::game::bricks::components::BrickShape::Cylinder => {
            if cache.cylinder_mesh.is_none() {
                cache.cylinder_mesh = Some(
                    meshes.add(crate::common::game::bricks::cylinder_brick_mesh()),
                );
            }
            cache.cylinder_mesh.clone().unwrap()
        }
        crate::common::game::bricks::components::BrickShape::Wedge => {
            if cache.wedge_mesh.is_none() {
                cache.wedge_mesh =
                    Some(meshes.add(crate::common::game::bricks::wedge_brick_mesh()));
            }
            cache.wedge_mesh.clone().unwrap()
        }
        crate::common::game::bricks::components::BrickShape::CornerWedge => {
            if cache.corner_wedge_mesh.is_none() {
                cache.corner_wedge_mesh = Some(
                    meshes.add(crate::common::game::bricks::corner_wedge_brick_mesh()),
                );
            }
            cache.corner_wedge_mesh.clone().unwrap()
        }
    };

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

    commands.entity(entity).insert(Mesh3d(mesh_handle));
    commands
        .entity(entity)
        .insert(crate::common::game::bricks::components::BrickMeshKey {
            shape,
            scale_key: crate::common::game::bricks::brick_scale_key(scale),
        });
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
