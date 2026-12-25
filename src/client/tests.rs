use crate::client::bricks::*;
#[cfg(feature = "bench")]
use crate::client::bench::*;
use crate::client::components::*;
use crate::client::interpolation::*;
use crate::client::mode::*;
use crate::client::network::*;
use crate::client::playtest::*;
use crate::client::prediction::*;
use crate::client::state::*;
use crate::client::visuals::*;
use crate::common::game::physics::PhysicsSimulationState;
use crate::common::net::components::NetworkTransform;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::*;
    use crate::client::*;

    #[test]
    fn fixed_tick_restores_the_latest_simulated_player_pose() {
        let mut app = App::new();
        app.insert_resource(Time::<Fixed>::default())
            .add_systems(PostUpdate, interpolate_local_player_transform)
            .add_systems(FixedFirst, restore_local_player_transform);
        let previous = Transform::IDENTITY;
        let latest = Transform::from_xyz(0.1, 0.2, 0.0)
            .with_rotation(Quat::from_rotation_y(0.25));
        let entity = app.world_mut().spawn((
            LocalPlayer,
            latest,
            LocalInterpState {
                prev: previous,
                curr: latest,
                initialized: true,
                ..default()
            },
        )).id();

        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(app.world().get::<Transform>(entity), Some(&previous));
        app.world_mut().run_schedule(FixedFirst);
        assert_eq!(app.world().get::<Transform>(entity), Some(&latest));
    }

    #[test]
    fn interpolation_delay_stays_within_buffer_even_with_high_latency() {
        let stats = ReplicationStats {
            inter_arrival_ema: 10.0,
            rtt: std::time::Duration::from_secs(2),
            jitter: std::time::Duration::from_secs(1),
            ..default()
        };
        assert_eq!(remote_interpolation_delay(&stats), REMOTE_INTERP_MAX_DELAY_SECS);
        assert!(remote_interpolation_delay(&stats) < REMOTE_INTERP_MAX_BUFFER_SECS);
        let low_jitter = ReplicationStats {
            rtt: std::time::Duration::from_secs(2),
            ..default()
        };
        assert!(remote_interpolation_delay(&low_jitter) < 0.07);
    }

    fn player(client_id: u64) -> crate::common::net::components::Player {
        crate::common::net::components::Player {
            client_id,
            ..default()
        }
    }

    #[test]
    fn indexes_confirmed_transforms_by_client() {
        let players = [player(1), player(2)];
        let transforms = [
            Transform::from_xyz(1.0, 2.0, 3.0),
            Transform::from_xyz(4.0, 5.0, 6.0),
        ];
        let mut index = std::collections::HashMap::new();

        index_confirmed_transforms(&mut index, players.iter().zip(transforms.iter()));

        assert_eq!(index.get(&1), Some(&transforms[0]));
        assert_eq!(index.get(&2), Some(&transforms[1]));
        assert_eq!(index.get(&3), None);
    }

    #[test]
    fn preserves_the_first_duplicate_transform() {
        let players = [player(1), player(1)];
        let transforms = [
            Transform::from_xyz(1.0, 0.0, 0.0),
            Transform::from_xyz(2.0, 0.0, 0.0),
        ];
        let mut index = std::collections::HashMap::new();

        index_confirmed_transforms(&mut index, players.iter().zip(transforms.iter()));

        assert_eq!(index.get(&1), Some(&transforms[0]));
    }

    fn sample_at(time: f64, translation: Vec3) -> ServerSample {
        ServerSample {
            received_at: time,
            translation,
            velocity: Vec3::ZERO,
        }
    }

    fn sample_moving(time: f64, translation: Vec3, velocity: Vec3) -> ServerSample {
        ServerSample {
            received_at: time,
            translation,
            velocity,
        }
    }

    fn movement_output(velocity: Vec3) -> crate::common::game::movement::CharacterMoveOutput {
        crate::common::game::movement::CharacterMoveOutput {
            velocity,
            position_y: Some(0.0),
            position_xz: Some(Vec2::ZERO),
            grounded: true,
            jumped: false,
        }
    }

    #[test]
    fn snap_triggers_on_large_disagreement() {
        let sample = sample_at(10.0, Vec3::new(0.0, 0.7, 0.0));
        assert!(should_snap_to_server(
            Some(&sample),
            Vec3::new(2.0, 0.7, 0.0),
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_ignores_small_disagreement() {

        let sample = sample_at(10.0, Vec3::new(0.0, 0.7, -0.2));
        assert!(!should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 0.7, 0.0),
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_ignores_stale_samples() {
        let sample = sample_at(10.0, Vec3::new(100.0, 0.7, 0.0));
        assert!(!should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 0.7, 0.0),
            10.0 + LOCAL_SERVER_SAMPLE_MAX_AGE + 1.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_ignores_missing_samples() {
        assert!(!should_snap_to_server(
            None,
            Vec3::new(0.0, 0.7, 0.0),
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_threshold_is_scale_invariant() {
        let sample = sample_at(10.0, Vec3::new(0.0, 0.7, 0.0));
        assert!(!should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 0.7, LOCAL_SNAP_THRESHOLD - 0.01),
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
        assert!(should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 0.7, LOCAL_SNAP_THRESHOLD + 0.01),
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_ignores_latency_gap_while_moving_fast() {
        let sample = sample_moving(10.0, Vec3::new(0.0, 0.7, 1.33), Vec3::new(0.0, 0.0, -40.0));
        assert!(!should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 0.7, 0.0),
            10.0 + 0.033,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_ignores_step_up_gap_while_moving_fast() {
        let sample = sample_moving(10.0, Vec3::new(0.0, 0.7, 1.33), Vec3::new(0.0, 0.0, -40.0));
        assert!(!should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 1.26, 0.0),
            10.0 + 0.033,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_still_fires_on_teleport_while_moving_fast() {
        let sample = sample_moving(10.0, Vec3::new(0.0, 0.7, 0.0), Vec3::new(0.0, 0.0, -40.0));
        assert!(should_snap_to_server(
            Some(&sample),
            Vec3::new(0.0, 0.7, -50.0),
            10.0 + 0.033,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
    }

    #[test]
    fn snap_tolerates_high_speed_extrapolation_gap() {
        let sample = sample_at(10.0, Vec3::new(0.0, 0.7, 0.0));
        let gap = Vec3::new(0.0, 0.7, LOCAL_SNAP_THRESHOLD + 1.0);
        assert!(should_snap_to_server(
            Some(&sample),
            gap,
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            0.0
        ));
        assert!(!should_snap_to_server(
            Some(&sample),
            gap,
            10.0,
            LOCAL_SNAP_THRESHOLD,
            LOCAL_SERVER_SAMPLE_MAX_AGE,
            std::time::Duration::ZERO,
            40.0
        ));
    }

    #[test]
    fn snap_sets_output_position_from_server() {
        let mut output = movement_output(Vec3::ZERO);
        snap_to_server(Vec3::new(3.0, 1.5, -7.0), &mut output);
        assert_eq!(output.position_xz, Some(Vec2::new(3.0, -7.0)));
        assert_eq!(output.position_y, Some(1.5));
    }

    fn validated_server_move(
        yaw: f32,
        in_first_person: bool,
        in_shift_lock: bool,
    ) -> crate::common::game::movement::ValidatedMove {
        crate::common::game::movement::ValidatedMove {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            grounded: true,
            yaw,
            in_first_person,
            in_shift_lock,
            accepted: true,
        }
    }

    #[test]
    fn shift_locked_moves_face_the_camera_yaw() {
        let yaw = 1.23;
        let locked = crate::server::player::server_rotation_from_move(&validated_server_move(
            yaw, false, true,
        ));
        assert!(locked.is_some());
        assert!(
            locked
                .unwrap()
                .angle_between(Quat::from_rotation_y(yaw + std::f32::consts::PI))
                < 1e-5
        );
        let first_person =
            crate::server::player::server_rotation_from_move(&validated_server_move(
                yaw, true, true,
            ));
        assert!(first_person.is_some());
        assert!(
            first_person
                .unwrap()
                .angle_between(Quat::from_rotation_y(yaw + std::f32::consts::PI))
                < 1e-5
        );
    }

    #[test]
    fn unlocked_idle_moves_keep_their_facing() {
        assert_eq!(
            crate::server::player::server_rotation_from_move(&validated_server_move(
                1.23, false, false
            )),
            None
        );
    }

    #[test]
    fn clears_stale_prediction_when_playtest_inactive() {
        let mut app = App::new();
        app.init_resource::<PlaytestState>();
        app.init_resource::<LocalPredictionState>();
        app.init_resource::<ReplicationStats>();
        app.init_resource::<crate::client::ui::chat_container::ChatContState>();
        app.init_resource::<crate::client::ui::ChatboxState>();
        app.init_resource::<crate::client::ui::chat_container::LocalUsername>();
        app.world_mut()
            .resource_mut::<LocalPredictionState>()
            .server_sample = Some(ServerSample {
            received_at: 10.0,
            translation: Vec3::new(8.0, 0.7, 5.0),
            velocity: Vec3::ZERO,
        });
        app.add_systems(Update, reset_playtest_transient_state);
        app.update();
        assert!(
            app.world()
                .resource::<LocalPredictionState>()
                .server_sample
                .is_none()
        );
    }

    #[test]
    fn keeps_prediction_while_playtest_active() {
        let mut app = App::new();
        app.init_resource::<PlaytestState>();
        app.init_resource::<LocalPredictionState>();
        app.init_resource::<ReplicationStats>();
        app.init_resource::<crate::client::ui::chat_container::ChatContState>();
        app.init_resource::<crate::client::ui::ChatboxState>();
        app.init_resource::<crate::client::ui::chat_container::LocalUsername>();
        app.world_mut().resource_mut::<PlaytestState>().active = true;
        app.world_mut()
            .resource_mut::<LocalPredictionState>()
            .server_sample = Some(ServerSample {
            received_at: 10.0,
            translation: Vec3::new(8.0, 0.7, 5.0),
            velocity: Vec3::ZERO,
        });
        app.add_systems(Update, reset_playtest_transient_state);
        app.update();
        assert!(
            app.world()
                .resource::<LocalPredictionState>()
                .server_sample
                .is_some()
        );
    }

    #[test]
    fn restores_studio_physics_after_playtest() {
        let mut time_physics = Time::<Physics>::default();
        time_physics.pause();
        let mut state = PhysicsSimulationState::Stopped;
        let mut playtest_physics = StudioPlaytestPhysicsState::default();

        update_studio_playtest_physics(true, &mut time_physics, &mut state, &mut playtest_physics);

        assert_eq!(state, PhysicsSimulationState::Running);
        assert!(!time_physics.is_paused());

        update_studio_playtest_physics(false, &mut time_physics, &mut state, &mut playtest_physics);

        assert_eq!(state, PhysicsSimulationState::Stopped);
        assert!(time_physics.is_paused());
    }

    #[test]
    fn interpolates_remote_brick_transforms_between_samples() {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
        app.init_resource::<ReplicationStats>();
        app.add_systems(Update, interpolate_remote_transforms);

        let brick = app
            .world_mut()
            .spawn((
                NetworkTransform {
                    translation: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                    velocity: Vec3::ZERO,
                    teleport_epoch: 0,
                },
                Transform::default(),
                crate::common::game::bricks::components::Brick,
            ))
            .id();

        for step in 1..=10u32 {
            app.world_mut()
                .entity_mut(brick)
                .get_mut::<NetworkTransform>()
                .unwrap()
                .translation
                .x = step as f32 * 0.1;
            app.update();
        }

        let transform = app.world().get::<Transform>(brick).unwrap();
        assert!(
            transform.translation.x > 0.1 && transform.translation.x < 1.0,
            "brick transform should lag smoothly between network samples instead of snapping, got x: {}",
            transform.translation.x
        );
    }

    #[test]
    fn remote_brick_moves_again_after_interpolation_goes_idle() {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
        app.init_resource::<ReplicationStats>();
        app.add_systems(Update, interpolate_remote_transforms);
        let brick = app.world_mut().spawn((
            NetworkTransform {
                translation: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
                velocity: Vec3::ZERO,
                teleport_epoch: 0,
            },
            Transform::default(),
            crate::common::game::bricks::components::Brick,
        )).id();
        for _ in 0..60 {
            app.update();
        }
        app.world_mut().get_mut::<NetworkTransform>(brick).unwrap().translation.x = 1.0;
        for _ in 0..12 {
            app.update();
        }
        assert_eq!(app.world().get::<Transform>(brick).unwrap().translation.x, 1.0);
    }

    #[test]
    fn stops_running_studio_physics_after_playtest() {
        let mut time_physics = Time::<Physics>::default();
        let mut state = PhysicsSimulationState::Running;
        let mut playtest_physics = StudioPlaytestPhysicsState::default();

        update_studio_playtest_physics(true, &mut time_physics, &mut state, &mut playtest_physics);
        update_studio_playtest_physics(false, &mut time_physics, &mut state, &mut playtest_physics);

        assert_eq!(state, PhysicsSimulationState::Stopped);
        assert!(time_physics.is_paused());
    }

    #[cfg(feature = "bench")]
    #[test]
    fn client_benchmark_spawns_deterministic_players() {
        let mut app = App::new();
        app.add_systems(Startup, spawn_client_benchmark);
        app.update();

        let player_count = app
            .world_mut()
            .query::<&crate::common::net::components::Player>()
            .iter(app.world())
            .count();
        assert_eq!(player_count, 300);
    }
