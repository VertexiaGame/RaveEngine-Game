use super::components;
use super::material::BrickMaterialCache;
use super::mesh::{brick_collider_for_shape, update_brick_meshes_on_shape_change};
use bevy::prelude::*;


#[cfg(feature = "bench")]
pub(crate) fn spawn_bricks_benchmark(mut commands: Commands) {
    use avian3d::prelude::*;

    commands.spawn((
        Name::new("BenchGround"),
        Transform::from_xyz(0.0, -0.56, 0.0),
        RigidBody::Static,
        Collider::cuboid(24.0, 0.56, 24.0),
        CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
    ));

    let mut index = 0u32;
    for x in 0..12u32 {
        for z in 0..12u32 {
            for y in 0..4u32 {
                let pos = Vec3::new(
                    (x as f32 - 5.5) * 1.2,
                    0.6 + y as f32 * 0.34,
                    (z as f32 - 5.5) * 0.65,
                );
                let shape = match index % 5 {
                    0 => components::BrickShape::Sphere,
                    1 => components::BrickShape::Cylinder,
                    2 => components::BrickShape::Wedge,
                    3 => components::BrickShape::CornerWedge,
                    _ => components::BrickShape::Block,
                };
                let collider = brick_collider_for_shape(shape);
                commands.spawn((
                    Name::new(format!("BenchBrick{}", index)),
                    components::Brick,
                    components::BrickShapeComponent { shape, disable_bevel: false },
                    components::BrickPhysics::default(),
                    components::BrickColor::default(),
                    Transform::from_translation(pos),
                    RigidBody::Dynamic,
                    collider,
                    CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                ));
                index += 1;
            }
        }
    }
    info!("BENCH: Spawned {} dynamic bricks", index);
}

#[cfg(feature = "bench")]
pub(crate) fn toggle_brick_shapes(
    mut frame: Local<u64>,
    mut query: Query<&mut components::BrickShapeComponent, With<components::Brick>>,
) {
    *frame += 1;
    if *frame % 15 != 0 {
        return;
    }
    for (i, mut shape) in query.iter_mut().enumerate() {
        if i % 4 == 0 {
            shape.shape = match shape.shape {
                components::BrickShape::Block => components::BrickShape::Sphere,
                components::BrickShape::Sphere => components::BrickShape::Cylinder,
                components::BrickShape::Cylinder => components::BrickShape::Wedge,
                components::BrickShape::Wedge => components::BrickShape::CornerWedge,
                components::BrickShape::CornerWedge => components::BrickShape::Block,
            };
        }
    }
}

#[cfg(feature = "bench")]
pub(crate) fn record_bricks_assets(
    meshes: Res<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
    mut stats: ResMut<crate::common::core::bench::BenchStats>,
) {
    stats.set_asset_counts(meshes.len(), materials.len());
}

#[cfg(feature = "bench")]
pub fn add_bricks_benchmark(app: &mut App) {
    app.insert_resource(crate::server::ServerSettings {
        map_path: String::new(),
        port: 0,
        bind_addr: std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
        netcode_key: [0u8; 32],
        protocol_id: 0,
        allow_unauthenticated: true,
    })
    .init_resource::<BrickMaterialCache>()
    .init_asset::<StandardMaterial>()
    .add_systems(Startup, spawn_bricks_benchmark)
    .add_systems(
        Update,
        (update_brick_meshes_on_shape_change, toggle_brick_shapes),
    )
    .add_systems(
        Last,
        record_bricks_assets.before(crate::common::core::bench::bench_finish_frame),
    );
}
