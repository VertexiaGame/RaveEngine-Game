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
use crate::common::game::{
    assets::components::Mesh as MeshComponent, bricks::components::BrickPhysics,
};

#[test]
fn physics_schedule_initializes_without_ambiguity_errors() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    app.finish();
    app.world_mut().run_schedule(PhysicsSchedule);
}

#[test]
fn thin_wall_blocks_fast_player_pushes_without_disabling_direct_pushes() {
    use crate::common::game::movement::{HARD_SPEED_LIMIT, PlayerMovementPlan};

    for blocked in [true, false] {
        let mut app = server_physics_test_app();
        app.insert_resource(Gravity(Vec3::ZERO));
        let world = app.world_mut();
        if blocked {
            world.spawn((
                RigidBody::Static,
                Collider::cuboid(0.02, 4.0, 4.0),
                Transform::from_xyz(0.31, 0.0, 0.0),
                CollisionLayers::from_bits(0b0001, u32::MAX),
            ));
        }
        let velocity = Vec3::X * HARD_SPEED_LIMIT;
        let player = world.spawn((
            RigidBody::Kinematic,
            Collider::cuboid(0.56, 1.4, 0.3276),
            Transform::IDENTITY,
            CollisionLayers::from_bits(0b0010, 0b0011),
            CustomPositionIntegration,
            ActiveCollisionHooks::MODIFY_CONTACTS,
            CollidingEntities::default(),
            LinearVelocity(velocity),
            PlayerMovementPlan { velocity, ..default() },
        )).id();
        let initial = Vec3::new(0.64, 0.0, 0.04);
        let object = world.spawn((
            RigidBody::Dynamic,
            Collider::cuboid(0.6, 0.6, 0.6),
            Transform::from_translation(initial),
            CollisionLayers::from_bits(0b0001, u32::MAX),
        )).id();

        for _ in 0..4 {
            app.update();
        }

        let world = app.world();
        let position = world.get::<Position>(object).unwrap().0;
        if blocked {
            assert!(position.distance(initial) < 1e-4);
            assert!(world.get::<LinearVelocity>(object).unwrap().0.length() < 1e-4);
            assert!(world.get::<AngularVelocity>(object).unwrap().0.length() < 1e-4);
            assert!(!world.get::<CollidingEntities>(player).unwrap().0.contains(&object));
        } else {
            assert!(position.x > initial.x + 0.01);
        }
    }
}

#[test]
fn a_moving_part_cannot_impart_velocity_to_a_player() {
    use crate::common::game::movement::PlayerMovementPlan;

    let mut app = server_physics_test_app();
    app.insert_resource(Gravity(Vec3::ZERO));
    let player = app.world_mut().spawn((
        RigidBody::Kinematic,
        Collider::cuboid(0.56, 1.4, 0.3276),
        CollisionLayers::from_bits(0b0010, 0b0011),
        CustomPositionIntegration,
        PlayerMovementPlan::default(),
        Transform::IDENTITY,
    )).id();
    let part = app.world_mut().spawn((
        RigidBody::Dynamic,
        Collider::cuboid(0.4, 0.4, 0.4),
        LinearVelocity(Vec3::X * 5.0),
        Transform::from_xyz(-1.0, 0.0, 0.0),
    )).id();

    for _ in 0..24 {
        app.update();
    }

    let world = app.world();
    assert!(world.get::<Position>(part).unwrap().0.x > -0.75);
    assert!(world.get::<LinearVelocity>(part).unwrap().0.x.abs() < 1.0);
    assert_eq!(world.get::<Position>(player).unwrap().0, Vec3::ZERO);
    assert_eq!(world.get::<LinearVelocity>(player).unwrap().0, Vec3::ZERO);
}

#[test]
fn anchored_part_velocity_moves_a_sleeping_part_on_top() {
    use crate::scripting::testing::{entity_of, eval, run_script, test_vm};

    let mut app = server_physics_test_app();
    let vm = test_vm(app.world_mut());
    run_script(
        &vm,
        r#"
        _G.belt = Instance.new("Part", workspace)
        _G.belt.Size = Vector3.new(20, 1, 20)
        _G.rider = Instance.new("Part", workspace)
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
        disable_bevel: false,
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
fn moving_a_brick_preserves_the_physics_managed_collider_scale() {
    use crate::common::game::bricks::components::{Brick, BrickShapeComponent};

    let mut app = server_physics_test_app();
    let brick = app.world_mut().spawn((
        Brick,
        BrickShapeComponent::default(),
        BrickPhysics { enabled: true, ..default() },
        Transform::IDENTITY,
    )).id();
    app.update();

    let effective_scale = Vec3::splat(2.0);
    app.world_mut().get_mut::<Collider>(brick).unwrap().set_scale(effective_scale, 10);
    app.world_mut().get_mut::<Transform>(brick).unwrap().translation = Vec3::X;
    app.world_mut().run_schedule(Update);
    assert_eq!(app.world().get::<Collider>(brick).unwrap().scale(), effective_scale);

    app.world_mut().get_mut::<Transform>(brick).unwrap().scale = Vec3::splat(3.0);
    app.update();
    app.update();
    assert_eq!(app.world().get::<Collider>(brick).unwrap().scale(), Vec3::splat(3.0));
}

#[test]
fn brick_with_render_mesh_still_gets_analytic_collider() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsSimulationPlugin));
    let transform = Transform::from_xyz(0.0, 0.0, 0.0);
    let shape = crate::common::game::bricks::components::BrickShapeComponent {
        shape: crate::common::game::bricks::components::BrickShape::Block,
        disable_bevel: false,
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

    let physics = crate::common::game::bricks::components::BrickPhysics::default();
    let mut commands = app.world_mut().commands();
    let attached = attach_brick_physics(
        &mut commands,
        entity,
        &Transform::default(),
        false,
        false,
        None,
        Some(&physics),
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
fn studio_mesh_physics_toggle_updates_the_body_in_both_directions() {
    use crate::studio::ui::panels::properties::entity::write_mesh_physics;

    let mut app = server_physics_test_app();
    let mesh = MeshComponent { asset_id: 7, normalize: false };
    let entity = app.world_mut().spawn((mesh, Transform::IDENTITY, BrickPhysics::default())).id();
    let mut cache = app.world_mut().resource_mut::<MeshAssetCache>();
    cache.colliders.insert((7, false), Collider::cuboid(1.0, 1.0, 1.0));
    cache.dynamic_colliders.insert((7, false), Collider::sphere(0.5));
    app.update();
    assert_eq!(app.world().get::<RigidBody>(entity), Some(&RigidBody::Static));

    for (enabled, expected) in [(true, RigidBody::Dynamic), (false, RigidBody::Static)] {
        let mut physics = *app.world().get::<BrickPhysics>(entity).unwrap();
        physics.enabled = enabled;
        write_mesh_physics(&mut app.world_mut().commands(), entity, physics);
        app.world_mut().flush();
        app.update();
        app.update();
        assert_eq!(app.world().get::<BrickPhysics>(entity).unwrap().enabled, enabled);
        assert_eq!(app.world().get::<RigidBody>(entity), Some(&expected));
    }
}

#[test]
fn mesh_collider_is_replaced_after_new_geometry_loads() {
    let mut app = server_physics_test_app();
    let first = MeshComponent {
        asset_id: 7,
        normalize: false,
    };
    let entity = app
        .world_mut()
        .spawn((Transform::default(), first, BrickPhysics::default()))
        .id();
    app.world_mut()
        .resource_mut::<MeshAssetCache>()
        .colliders
        .insert((7, false), Collider::cuboid(1.0, 1.0, 1.0));
    app.update();
    assert!(app.world().get::<Collider>(entity).is_some());

    app.world_mut().get_mut::<MeshComponent>(entity).unwrap().asset_id = 8;
    app.update();
    assert!(app.world().get::<Collider>(entity).is_none());

    app.world_mut()
        .resource_mut::<MeshAssetCache>()
        .colliders
        .insert((8, false), Collider::cuboid(2.0, 2.0, 2.0));
    app.update();
    let bounds = app.world().get::<Collider>(entity).unwrap()
        .aabb(Vec3::ZERO, Quat::IDENTITY);
    assert_eq!(bounds.max, Vec3::ONE);
}

#[test]
fn cloned_mesh_collides_when_its_geometry_loads() {
    use crate::scripting::testing::{entity_of, run_script, test_vm};

    let mut app = server_physics_test_app();
    let vm = test_vm(app.world_mut());
    run_script(
        &vm,
        r#"
        local template = Instance.new("Mesh")
        template.ID = "mesh/7"
        _G.floor = template:Clone()
        _G.floor.Position = Vector3.new(10, 0, 0)
        _G.floor.Parent = workspace
        _G.rider = Instance.new("Part", workspace)
        _G.rider.Position = Vector3.new(10, 3, 0)
        _G.rider.Anchored = false
        "#,
    );
    let floor = entity_of(&vm, "floor");
    let rider = entity_of(&vm, "rider");

    app.update();
    assert!(app.world().get::<Collider>(floor).is_none());
    app.world_mut().resource_mut::<MeshAssetCache>().colliders.insert(
        (7, false),
        Collider::trimesh(
            vec![
                Vec3::new(-1.0, 0.0, -1.0),
                Vec3::new(-1.0, 0.0, 1.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(1.0, 0.0, -1.0),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        ),
    );
    for _ in 0..60 {
        app.update();
    }

    assert_eq!(app.world().get::<RigidBody>(floor), Some(&RigidBody::Static));
    assert!(app.world().get::<Collider>(floor).is_some());
    let height = app.world().get::<Transform>(rider).unwrap().translation.y;
    assert!((height - 0.14).abs() < 0.05, "rider height was {height}");
}

#[test]
fn launched_mesh_clone_collides_with_a_brick_floor() {
    use crate::common::game::assets::{meshdata::LoadedMeshData, meshes::build_mesh_colliders};
    use crate::scripting::testing::{entity_of, run_script, test_vm};

    let mut app = server_physics_test_app();
    let vm = test_vm(app.world_mut());
    run_script(
        &vm,
        r#"
        local floor = Instance.new("Part", workspace)
        floor.Size = Vector3.new(1000, 1, 100)
        local tea = Instance.new("Mesh")
        tea.ID = "mesh/38"
        tea.Position = Vector3.new(0, 100, 0)
        _G.pot = tea:Clone()
        _G.pot.Anchored = false
        _G.pot.Position = Vector3.new(-18, 20, 6)
        _G.pot.Velocity = Vector3.new(80, -10, 0)
        _G.pot.Parent = workspace
        "#,
    );
    let pot = entity_of(&vm, "pot");

    app.update();
    assert!(app.world().get::<RigidBody>(pot).is_none());
    assert_eq!(
        app.world().get::<LinearVelocity>(pot).unwrap().0,
        Vec3::new(80.0, -10.0, 0.0) * 0.28
    );
    let (anchored_collider, dynamic_collider) = build_mesh_colliders(&LoadedMeshData {
        positions: vec![
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.5],
            [0.5, 0.0, 0.0],
            [0.0, 0.5, 0.0],
        ],
        indices: vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3],
        ..default()
    })
    .unwrap();
    {
        let mut cache = app.world_mut().resource_mut::<MeshAssetCache>();
        cache.colliders.insert((38, false), anchored_collider);
        cache.dynamic_colliders.insert((38, false), dynamic_collider);
    }
    for _ in 0..100 {
        app.update();
    }

    assert_eq!(app.world().get::<RigidBody>(pot), Some(&RigidBody::Dynamic));
    assert!(matches!(
        app.world().get::<Collider>(pot).unwrap().shape().as_typed_shape(),
        avian3d::parry::shape::TypedShape::ConvexPolyhedron(_)
    ));
    let position = app.world().get::<Transform>(pot).unwrap().translation;
    assert!(position.x > 0.0, "teapot position was {position}");
    assert!((-0.1..1.0).contains(&position.y), "teapot position was {position}");

    run_script(&vm, "_G.pot.Anchored = true");
    app.update();
    assert_eq!(app.world().get::<RigidBody>(pot), Some(&RigidBody::Static));
    assert!(
        app.world()
            .get::<Collider>(pot)
            .unwrap()
            .shape()
            .as_trimesh()
            .is_some()
    );
}

#[test]
fn playtest_mesh_falls_from_the_initial_pose_without_an_editor_play_action() {
    let mesh = MeshComponent {
        asset_id: 38,
        normalize: false,
    };
    let mut editor_cache = MeshAssetCache::default();
    editor_cache
        .dynamic_colliders
        .insert((mesh.asset_id, mesh.normalize), Collider::cuboid(1.0, 1.0, 1.0));

    let mut app = server_physics_test_app();
    app.insert_resource(editor_cache.for_playtest_server());
    let initial_pose = Transform::from_xyz(0.0, 10.0, 0.0);
    let entity = app
        .world_mut()
        .spawn((
            mesh,
            BrickPhysics {
                enabled: true,
                ..default()
            },
            initial_pose,
        ))
        .id();

    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        app.world().get::<RigidBody>(entity),
        Some(&RigidBody::Dynamic)
    );
    assert!(app.world().get::<Transform>(entity).unwrap().translation.y < initial_pose.translation.y);
    assert_eq!(
        app.world().get::<TransformBackup>(entity).unwrap().0,
        initial_pose
    );
}

#[test]
fn planar_mesh_dynamic_collider_keeps_its_local_offset() {
    use crate::common::game::assets::{meshdata::LoadedMeshData, meshes::build_mesh_colliders};

    let (_, dynamic_collider) = build_mesh_colliders(&LoadedMeshData {
        positions: vec![[2.0, 3.0, 4.0], [4.0, 3.0, 4.0], [2.0, 3.0, 6.0]],
        indices: vec![0, 1, 2],
        ..default()
    })
    .unwrap();
    let bounds = dynamic_collider.aabb(Vec3::ZERO, Quat::IDENTITY);
    assert!(bounds.min.abs_diff_eq(Vec3::new(2.0, 2.995, 4.0), 1e-4));
    assert!(bounds.max.abs_diff_eq(Vec3::new(4.0, 3.005, 6.0), 1e-4));
}

fn dense_sphere() -> crate::common::game::assets::meshdata::LoadedMeshData {
    let mesh = Sphere::new(0.5).mesh().uv(64, 48);
    crate::common::game::assets::meshdata::LoadedMeshData {
        positions: mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .to_vec(),
        indices: mesh.indices().unwrap().iter().map(|i| i as u32).collect(),
        ..default()
    }
}

#[test]
fn dense_mesh_only_simplifies_the_dynamic_shape() {
    use crate::common::game::assets::meshes::build_mesh_colliders;

    let mut data = dense_sphere();
    for point in &mut data.positions {
        point[0] += 3.0;
        point[1] *= 0.1;
    }
    let (fixed, moving) = build_mesh_colliders(&data).unwrap();
    assert!(fixed.shape().as_trimesh().unwrap().vertices().len() > 2000);
    assert!(
        moving
            .shape()
            .as_convex_polyhedron()
            .unwrap()
            .points()
            .len()
            <= 98
    );
    let original = fixed.aabb(Vec3::ZERO, Quat::IDENTITY);
    let simplified = moving.aabb(Vec3::ZERO, Quat::IDENTITY);
    assert!(original.min.abs_diff_eq(simplified.min, 1e-5));
    assert!(original.max.abs_diff_eq(simplified.max, 1e-5));
}

#[test]
fn scaled_mesh_colliders_share_only_matching_geometry() {
    use std::sync::Arc;

    let mut cache = MeshAssetCache::default();
    let key = (42, false);
    cache.dynamic_colliders.insert(key, Collider::sphere(1.0));
    let scale = Vec3::splat(2.0);
    let first = cache.scaled_collider(key, true, scale).unwrap();
    let second = cache.scaled_collider(key, true, scale).unwrap();
    assert!(Arc::ptr_eq(
        &first.shape_scaled().0,
        &second.shape_scaled().0
    ));
    cache.dynamic_colliders.insert(key, Collider::sphere(3.0));
    let replaced = cache.scaled_collider(key, true, scale).unwrap();
    assert_eq!(replaced.aabb(Vec3::ZERO, Quat::IDENTITY).max.x, 6.0);
    let resized = cache.scaled_collider(key, true, Vec3::splat(4.0)).unwrap();
    assert_eq!(resized.aabb(Vec3::ZERO, Quat::IDENTITY).max.x, 12.0);
}

#[test]
fn server_simulates_500_dense_meshes() {
    use crate::common::game::assets::meshes::build_mesh_colliders;
    use std::time::Instant;

    let mut app = server_physics_test_app();
    let (_, collider) = build_mesh_colliders(&dense_sphere()).unwrap();
    app.world_mut()
        .resource_mut::<MeshAssetCache>()
        .dynamic_colliders
        .insert((42, false), collider);
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(40.0, 1.0, 40.0),
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    for i in 0..500 {
        let x = (i % 10) as f32 - 4.5;
        let z = ((i / 10) % 10) as f32 - 4.5;
        app.world_mut().spawn((
            MeshComponent {
                asset_id: 42,
                normalize: false,
            },
            BrickPhysics {
                enabled: true,
                ..default()
            },
            Transform::from_xyz(x, 1.0 + (i / 100) as f32, z).with_scale(Vec3::splat(0.9)),
        ));
    }
    let start = Instant::now();
    app.update();
    let attached = Instant::now();
    for _ in 0..90 {
        app.update();
    }
    eprintln!(
        "500 meshes attached in {:?}, 90 updates in {:?}",
        attached - start,
        attached.elapsed()
    );
    let world = app.world_mut();
    let mut meshes = world.query_filtered::<(&RigidBody, &Transform), With<MeshComponent>>();
    assert_eq!(meshes.iter(world).count(), 500);
    for (body, transform) in meshes.iter(world) {
        assert!(body.is_dynamic());
        assert!(transform.translation.is_finite() && transform.rotation.is_finite());
        assert!(transform.translation.y > 0.0 && transform.translation.y < 5.0);
    }
}

fn server_physics_test_app() -> App {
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
    app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
    app.finish();
    app.cleanup();
    app
}

#[test]
fn incomplete_brick_components_wait_for_replication() {
    use super::bricks::{physics_components_ready, sanitize_brick_transform};
    use crate::common::game::bricks::components::{BrickPhysics, BrickShape, BrickShapeComponent};

    let shape = BrickShapeComponent {
        shape: BrickShape::Block,
        disable_bevel: false,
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
        disable_bevel: false,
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
