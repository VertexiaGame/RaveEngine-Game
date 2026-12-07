use super::*;
use super::bricks::attach_brick_physics;
use super::plugin::PhysicsSimulationPlugin;
use super::state::{
    PhysicsSimulationState, SERVER_RESTITUTION_ITERATIONS, SERVER_SUBSTEP_COUNT,
    SERVER_TIME_TO_SLEEP,
};
use avian3d::dynamics::rigid_body::sleeping::TimeToSleep;
use avian3d::dynamics::solver::SolverConfig;
use avian3d::dynamics::solver::schedule::SubstepCount;
use avian3d::prelude::*;
use bevy::prelude::*;
use crate::common::game::assets::MeshAssetCache;
use crate::common::game::assets::components::Mesh as MeshComponent;

#[test]
fn physics_schedule_initializes_without_ambiguity_errors() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    app.finish();
    app.world_mut().run_schedule(PhysicsSchedule);
}

#[test]
fn anchored_part_velocity_moves_a_sleeping_part_on_top() {
    use crate::scripting::testing::{entity_of, eval, run_script, test_vm};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin))
        .insert_resource(server_settings())
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .init_resource::<Assets<Mesh>>()
        .init_resource::<MeshAssetCache>()
        .add_message::<AssetEvent<Mesh>>()
        .init_resource::<avian3d::collider_tree::ColliderTreeDiagnostics>()
        .init_resource::<avian3d::collision::CollisionDiagnostics>()
        .init_resource::<avian3d::dynamics::solver::SolverDiagnostics>()
        .init_resource::<avian3d::spatial_query::SpatialQueryDiagnostics>();
    app.finish();
    app.cleanup();

    let vm = test_vm(app.world_mut());
    run_script(
        &vm,
        r#"
        _G.belt = Instance.new("Part")
        _G.belt.Size = Vector3.new(20, 1, 20)
        _G.rider = Instance.new("Part")
        _G.rider.Size = Vector3.new(1, 1, 1)
        _G.rider.Position = Vector3.new(0, 2, 0)
        _G.rider.Anchored = false
        "#,
    );
    let belt = entity_of(&vm, "belt");
    let rider = entity_of(&vm, "rider");

    for _ in 0..90 {
        app.update();
    }
    assert!(app.world().get::<Sleeping>(rider).is_some());

    run_script(&vm, "_G.belt.Velocity = Vector3.new(10, 0, 0)");
    assert_eq!(eval::<f32>(&vm, "return _G.belt.Velocity.X"), 10.0);
    for _ in 0..20 {
        app.update();
    }
    assert!(app.world().get::<LinearVelocity>(rider).unwrap().0.x > 0.1);
    assert_eq!(
        app.world().get::<Transform>(belt).unwrap().translation,
        Vec3::ZERO
    );
}

fn server_settings() -> crate::server::ServerSettings {
    crate::server::ServerSettings {
        map_path: String::new(),
        port: 0,
        bind_addr: std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
        netcode_key: [0u8; 32],
        protocol_id: 0,
        allow_unauthenticated: true,
    }
}

#[test]
fn server_applies_physics_performance_tuning() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    app.insert_resource(server_settings());
    app.finish();
    app.world_mut().run_schedule(Startup);
    assert_eq!(
        app.world().resource::<SubstepCount>().0,
        SERVER_SUBSTEP_COUNT
    );
    assert_eq!(
        app.world().resource::<TimeToSleep>().0,
        SERVER_TIME_TO_SLEEP
    );
    assert_eq!(
        app.world()
            .resource::<SolverConfig>()
            .restitution_iterations,
        SERVER_RESTITUTION_ITERATIONS
    );
    assert_eq!(
        *app.world().resource::<PhysicsSimulationState>(),
        PhysicsSimulationState::Running
    );
}

#[test]
fn non_server_keeps_default_physics_tuning() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    app.finish();
    app.world_mut().run_schedule(Startup);
    assert_eq!(app.world().resource::<SubstepCount>().0, 6);
    assert_eq!(*app.world().resource::<PhysicsSimulationState>(), PhysicsSimulationState::Stopped);
}

#[test]
fn brick_collider_scale_matches_transform_scale() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    let transform = Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(2.0, 1.0, 2.0));
    let shape = crate::common::game::bricks::components::BrickShapeComponent {
        shape: crate::common::game::bricks::components::BrickShape::Sphere,
    };
    let entity = app.world_mut().spawn((transform, shape)).id();
    let mut commands = app.world_mut().commands();
    attach_brick_physics(
        &mut commands,
        entity,
        &transform,
        false,
        true,
        Some(&shape),
        None,
        None,
        None,
        None,
        None,
    );
    app.world_mut().flush();

    let collider = app
        .world_mut()
        .query::<&Collider>()
        .get(app.world(), entity)
        .unwrap();
    assert_eq!(collider.scale(), Vec3::new(2.0, 1.0, 2.0));
}

#[test]
fn brick_with_render_mesh_still_gets_analytic_collider() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    let transform = Transform::from_xyz(0.0, 0.0, 0.0);
    let shape = crate::common::game::bricks::components::BrickShapeComponent {
        shape: crate::common::game::bricks::components::BrickShape::Block,
    };
    let entity = app.world_mut().spawn((transform, shape)).id();
    let mut commands = app.world_mut().commands();
    let attached = attach_brick_physics(
        &mut commands,
        entity,
        &transform,
        false,
        true,
        Some(&shape),
        None,
        Some(&Mesh3d(Handle::default())),
        None,
        None,
        None,
    );
    assert!(attached);
    app.world_mut().flush();

    let collider = app
        .world_mut()
        .query::<&Collider>()
        .get(app.world(), entity)
        .unwrap();
    assert!(matches!(
        collider.shape().as_typed_shape(),
        avian3d::parry::shape::TypedShape::Cuboid(_)
    ));
}

#[test]
fn mesh_collider_comes_from_cached_model_geometry() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    let mesh_comp = MeshComponent {
        asset_id: 7,
        normalize: false,
    };
    let entity = app
        .world_mut()
        .spawn((Transform::default(), mesh_comp))
        .id();

    let mut cache = MeshAssetCache::default();
    let collider = Collider::trimesh(
        vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
        vec![[0, 1, 2], [0, 2, 3]],
    );
    cache.colliders.insert((7, false), collider);

    let mut commands = app.world_mut().commands();
    let attached = attach_brick_physics(
        &mut commands,
        entity,
        &Transform::default(),
        false,
        false,
        None,
        None,
        None,
        None,
        Some(&mesh_comp),
        Some(&cache),
    );
    assert!(attached);
    app.world_mut().flush();

    let collider = app
        .world_mut()
        .query::<&Collider>()
        .get(app.world(), entity)
        .unwrap();
    assert_eq!(collider.scale(), Vec3::ONE);
    let aabb = collider.aabb(Vec3::ZERO, Quat::IDENTITY);
    assert!(aabb.min.abs_diff_eq(Vec3::ZERO, 1e-4));
    assert!(aabb.max.abs_diff_eq(Vec3::ONE, 1e-4));
}

#[test]
fn mesh_collider_waits_for_loaded_model() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    let mesh_comp = MeshComponent {
        asset_id: 9,
        normalize: true,
    };
    let entity = app
        .world_mut()
        .spawn((Transform::default(), mesh_comp))
        .id();

    let mut commands = app.world_mut().commands();
    let attached = attach_brick_physics(
        &mut commands,
        entity,
        &Transform::default(),
        false,
        false,
        None,
        None,
        None,
        None,
        Some(&mesh_comp),
        Some(&MeshAssetCache::default()),
    );
    app.world_mut().flush();
    assert!(!attached);
    assert!(
        app.world_mut()
            .query::<&Collider>()
            .get(app.world(), entity)
            .is_err()
    );
}

#[test]
fn incomplete_brick_components_wait_for_replication() {
    use super::bricks::{physics_components_ready, sanitize_brick_transform};
    use crate::common::game::bricks::components::{BrickPhysics, BrickShape, BrickShapeComponent};

    let shape = BrickShapeComponent {
        shape: BrickShape::Block,
    };
    let phys = BrickPhysics::default();
    let mesh_comp = MeshComponent {
        asset_id: 1,
        normalize: false,
    };
    assert!(physics_components_ready(true, Some(&shape), Some(&phys), None));
    assert!(!physics_components_ready(true, None, Some(&phys), None));
    assert!(!physics_components_ready(true, Some(&shape), None, None));
    assert!(!physics_components_ready(false, None, None, Some(&mesh_comp)));
    assert!(!physics_components_ready(false, None, Some(&phys), None));
    assert!(physics_components_ready(
        false,
        None,
        Some(&phys),
        Some(&mesh_comp)
    ));

    let bad = Transform {
        translation: Vec3::new(f32::NAN, 0.0, 0.0),
        rotation: Quat::from_xyzw(0.0, 0.0, 0.0, 0.0),
        scale: Vec3::ZERO,
    };
    let clean = sanitize_brick_transform(&bad);
    assert!(clean.translation.is_finite());
    assert!(clean.rotation.is_normalized());
    assert!(clean.scale.min_element() >= 0.01);
}

#[test]
fn corrupt_physics_values_are_sanitized() {
    use crate::common::game::bricks::components::{BrickPhysics, BrickShape, BrickShapeComponent};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    let transform = Transform::from_xyz(0.0, 1.0, 0.0);
    let shape = BrickShapeComponent {
        shape: BrickShape::Block,
    };
    let phys = BrickPhysics {
        enabled: true,
        bounciness: f32::NAN,
        player_can_collide: true,
        friction: f32::INFINITY,
        gravity_scale: f32::NAN,
        mass: -5.0,
    };
    let entity = app.world_mut().spawn((transform, shape, phys)).id();
    let mut commands = app.world_mut().commands();
    let attached = attach_brick_physics(
        &mut commands,
        entity,
        &transform,
        false,
        true,
        Some(&shape),
        Some(&phys),
        None,
        None,
        None,
        None,
    );
    assert!(attached);
    app.world_mut().flush();
    let friction = app.world().get::<Friction>(entity).unwrap();
    assert!(friction.dynamic_coefficient.is_finite());
    assert!(friction.static_coefficient.is_finite());
    let restitution = app.world().get::<Restitution>(entity).unwrap();
    assert!(restitution.coefficient.is_finite());
    let mass = app.world().get::<Mass>(entity).unwrap();
    assert!(mass.0.is_finite() && mass.0 > 0.0);
    let gravity = app.world().get::<GravityScale>(entity).unwrap();
    assert!(gravity.0.is_finite());
}
