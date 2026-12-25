use crate::common::game::movement::*;
use bevy::prelude::*;
    use crate::common::game::movement::*;

    fn config() -> MoveValidationConfig {
        MoveValidationConfig::new(HARD_SPEED_LIMIT, MAX_FALL_SPEED, 14.0, 52.332)
    }

    fn claim(position: Vec3) -> ClientMoveClaim {
        ClientMoveClaim {
            position,
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
        }
    }

    fn accepted(m: &ValidatedMove) -> &ValidatedMove {
        assert!(m.accepted, "move was rejected: {m:?}");
        m
    }

    #[test]
    fn accepts_step_up_rise_even_when_messages_arrive_in_bursts() {
        let mut budget = VALIDATION_BUDGET_MAX;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(0.0, 0.98, 0.0)),
            0.0,
            &config(),
            &mut budget,
        );
        accepted(&out);
    }

    #[test]
    fn accepts_max_speed_displacement_even_when_messages_arrive_in_bursts() {
        let mut budget = VALIDATION_BUDGET_MAX;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(0.0, 0.7, -HARD_SPEED_LIMIT / 60.0)),
            0.0,
            &config(),
            &mut budget,
        );
        accepted(&out);
    }

    #[test]
    fn accepts_normal_walking() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::new(0.0, 0.0, -4.48),
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let mut last = prev;
        for _ in 0..60 {
            let next = validate_client_move(
                Some(&last),
                claim(Vec3::new(0.0, 0.7, last.position.z - 4.48 / 60.0)),
                1.0 / 60.0,
                &config(),
                &mut budget,
            );
            accepted(&next);
            last = next;
        }
        assert!((last.position.z - (-4.48)).abs() < 0.01);
    }

    #[test]
    fn accepts_jump_rise_and_fall() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::new(0.0, 0.0, 0.0),
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let mut last = prev;
        let rise = validate_client_move(
            Some(&last),
            claim(Vec3::new(0.0, 0.7 + 14.0 / 60.0, 0.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        accepted(&rise);
        last = rise;
        let fall = validate_client_move(
            Some(&last),
            claim(Vec3::new(0.0, last.position.y - MAX_FALL_SPEED / 60.0, 0.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        accepted(&fall);
    }

    #[test]
    fn rejects_teleport() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(50.0, 0.7, 0.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        assert!(!out.accepted);
        let capacity = HARD_SPEED_LIMIT + VALIDATION_SUPPORT_ALLOWANCE;
        assert!(out.position.x <= capacity / 60.0 + VALIDATION_HORIZ_GRACE + 1e-3);
    }

    #[test]
    fn rejects_sustained_overspeed() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::new(0.0, 0.0, -HARD_SPEED_LIMIT * 2.0),
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let mut last = prev;
        let mut rejected = 0;
        for _ in 0..120 {
            let next = validate_client_move(
                Some(&last),
                claim(Vec3::new(
                    0.0,
                    0.7,
                    last.position.z - HARD_SPEED_LIMIT * 2.0 / 60.0,
                )),
                1.0 / 60.0,
                &config(),
                &mut budget,
            );
            if !next.accepted {
                rejected += 1;
            }
            last = next;
        }
        assert!(
            rejected > 0,
            "sustained 2x overspeed must eventually be clamped"
        );
        assert!(
            last.position.z > -HARD_SPEED_LIMIT * 2.0 * 2.0,
            "cheater traveled too far: z={}",
            last.position.z
        );
    }

    #[test]
    fn clamps_super_jump_rise() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(0.0, 0.7 + 100.0, 0.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        assert!(!out.accepted);
        let max_rise = (14.0 + VALIDATION_RISE_ALLOWANCE) / 60.0 + VALIDATION_VERT_GRACE;
        assert!((out.position.y - (0.7 + max_rise)).abs() < 1e-3);
    }

    #[test]
    fn clamps_terminal_fall() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 50.0, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(0.0, 0.0, 0.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        assert!(!out.accepted);
        let max_fall = MAX_FALL_SPEED / 60.0 + 0.5 * 52.332 / 3600.0 + VALIDATION_VERT_GRACE;
        assert!((out.position.y - (50.0 - max_fall)).abs() < 1e-3);
    }

    #[test]
    fn rejects_nan_and_reuses_last_position() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(3.0, 0.7, -2.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(f32::NAN, 0.7, -2.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        assert!(!out.accepted);
        assert_eq!(out.position, prev.position);
    }

    #[test]
    fn accepts_small_bursts_within_budget() {
        let mut budget = VALIDATION_BUDGET_MAX;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let out = validate_client_move(
            Some(&prev),
            claim(Vec3::new(0.0, 0.7, -1.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        assert!(
            out.accepted,
            "a small burst within the budget must be accepted"
        );
    }

    #[test]
    fn clamps_overspeed_velocity() {
        let mut budget = 0.0;
        let prev = ValidatedMove {
            position: Vec3::new(0.0, 0.7, 0.0),
            velocity: Vec3::ZERO,
            grounded: true,
            yaw: 0.0,
            in_first_person: false,
            in_shift_lock: false,
            accepted: true,
        };
        let mut claim = claim(Vec3::new(0.0, 0.7, 0.0));
        claim.velocity = Vec3::new(0.0, 0.0, -500.0);
        let out = validate_client_move(Some(&prev), claim, 1.0 / 60.0, &config(), &mut budget);
        assert!(!out.accepted);
        let max_horizontal =
            (HARD_SPEED_LIMIT + VALIDATION_SUPPORT_ALLOWANCE) * VALIDATION_VELOCITY_TOLERANCE;
        assert!((out.velocity.z.abs() - max_horizontal).abs() < 1e-3);
    }

    #[test]
    fn first_move_is_accepted_unconditionally() {
        let mut budget = 0.0;
        let out = validate_client_move(
            None,
            claim(Vec3::new(42.0, 3.0, -7.0)),
            1.0 / 60.0,
            &config(),
            &mut budget,
        );
        accepted(&out);
        assert_eq!(out.position, Vec3::new(42.0, 3.0, -7.0));
    }

    #[test]
    fn gravity_pulls_velocity_down() {
        let velocity = apply_gravity(Vec3::ZERO, 52.332, 1.0 / 60.0);
        assert!((velocity.y + 52.332 / 60.0).abs() < 1e-4);
    }

    #[test]
    fn gravity_scales_with_player_gravity() {
        let velocity = apply_gravity(Vec3::ZERO, 2.0 * 52.332, 1.0 / 60.0);
        assert!((velocity.y + 2.0 * 52.332 / 60.0).abs() < 1e-4);
    }

    #[test]
    fn gravity_clamps_fall_speed() {
        let velocity = apply_gravity(
            Vec3::NEG_Y * (MAX_FALL_SPEED * 3.0),
            52.332,
            1.0 / 60.0,
        );
        assert_eq!(velocity.y, -MAX_FALL_SPEED);
    }

    #[test]
    fn grounded_movement_starts_and_reverses_at_full_speed() {
        let mut horizontal = Vec2::ZERO;
        for direction in [Vec2::NEG_Y, Vec2::X, Vec2::NEG_X] {
            horizontal = horizontal_acceleration(
                horizontal,
                true,
                direction,
                DEFAULT_WALK_SPEED,
                1.0 / 60.0,
                SpeedResponse::Linear,
            );
            assert_eq!(horizontal, direction * DEFAULT_WALK_SPEED);
        }
    }

    #[test]
    fn exponential_acceleration_converges_to_walk_speed() {
        let mut horizontal = Vec2::ZERO;
        for _ in 0..240 {
            horizontal = horizontal_acceleration(
                horizontal,
                true,
                Vec2::new(0.0, -1.0),
                DEFAULT_WALK_SPEED,
                1.0 / 60.0,
                SpeedResponse::Exponential,
            );
        }
        assert!((horizontal.y + DEFAULT_WALK_SPEED).abs() < 0.05);
    }

    #[test]
    fn exponential_acceleration_is_smooth() {
        let first = horizontal_acceleration(
            Vec2::ZERO,
            true,
            Vec2::new(0.0, -1.0),
            DEFAULT_WALK_SPEED,
            1.0 / 60.0,
            SpeedResponse::Exponential,
        );
        let second = horizontal_acceleration(
            first,
            true,
            Vec2::new(0.0, -1.0),
            DEFAULT_WALK_SPEED,
            1.0 / 60.0,
            SpeedResponse::Exponential,
        );
        assert!(second.length() > first.length());
        assert!(second.length() < DEFAULT_WALK_SPEED);
    }

    #[test]
    fn grounded_movement_stops_without_input() {
        let horizontal = horizontal_acceleration(
            Vec2::NEG_Y * DEFAULT_WALK_SPEED,
            true,
            Vec2::ZERO,
            DEFAULT_WALK_SPEED,
            1.0 / 60.0,
            SpeedResponse::Linear,
        );
        assert_eq!(horizontal, Vec2::ZERO);
    }

    #[test]
    fn air_acceleration_is_slower_than_ground() {
        let air = horizontal_acceleration(
            Vec2::ZERO,
            false,
            Vec2::new(0.0, -1.0),
            DEFAULT_WALK_SPEED,
            1.0 / 60.0,
            SpeedResponse::Linear,
        );
        let ground = horizontal_acceleration(
            Vec2::ZERO,
            true,
            Vec2::new(0.0, -1.0),
            DEFAULT_WALK_SPEED,
            1.0 / 60.0,
            SpeedResponse::Linear,
        );
        assert!(air.length() < ground.length());
    }

    #[test]
    fn clamps_to_hard_speed_limit() {
        let horizontal = horizontal_acceleration(
            Vec2::new(HARD_SPEED_LIMIT * 2.0, 0.0),
            true,
            Vec2::new(1.0, 0.0),
            HARD_SPEED_LIMIT,
            1.0 / 60.0,
            SpeedResponse::Linear,
        );
        assert!((horizontal.length() - HARD_SPEED_LIMIT).abs() < 1e-4);
    }

    #[test]
    fn high_configured_speed_is_not_clamped_to_hard_limit() {
        let fast = HARD_SPEED_LIMIT * 3.0;
        let mut horizontal = Vec2::ZERO;
        for _ in 0..600 {
            horizontal = horizontal_acceleration(
                horizontal,
                true,
                Vec2::new(1.0, 0.0),
                fast,
                1.0 / 60.0,
                SpeedResponse::Linear,
            );
        }
        assert!((horizontal.length() - fast).abs() < 0.05);
    }

    #[test]
    fn jumps_immediately_when_grounded() {
        let mut state = CharacterMoveState::default();
        assert!(update_jump(&mut state, true, true, 0.0));
        assert_eq!(state.jump_buffered_at, None);
    }

    #[test]
    fn buffered_jump_fires_on_landing() {
        let mut state = CharacterMoveState::default();
        assert!(!update_jump(&mut state, false, true, 0.0));
        assert!(update_jump(&mut state, true, true, 0.1));
    }

    #[test]
    fn stale_jump_buffer_expires() {
        let mut state = CharacterMoveState {
            jump_buffered_at: Some(0.0),
            ..default()
        };
        assert!(!update_jump(
            &mut state,
            true,
            false,
            JUMP_BUFFER_SECS + 0.1
        ));
    }

    #[test]
    fn coyote_jump_works_once_after_leaving_ground() {
        let mut state = CharacterMoveState::default();
        assert!(!update_jump(&mut state, true, false, 0.0));
        assert!(update_jump(&mut state, false, true, 0.075));
        assert!(!update_jump(&mut state, false, false, 0.08));
        assert!(!update_jump(&mut state, false, true, 0.09));
    }

    #[test]
    fn buffered_press_still_fires_on_landing_but_not_mid_air() {
        let mut state = CharacterMoveState::default();
        assert!(!update_jump(&mut state, true, false, 0.0));
        assert!(!update_jump(&mut state, false, true, 0.3));
        assert!(update_jump(&mut state, true, false, 0.35));
    }

    #[test]
    fn held_jump_repeats_on_first_landing_contact() {
        let mut state = CharacterMoveState::default();
        assert!(update_jump(&mut state, true, true, 0.0));
        assert!(!update_jump(&mut state, false, true, 0.016));
        assert!(update_jump(&mut state, true, true, 0.5));
    }

    #[test]
    fn held_jump_never_fires_mid_air() {
        let mut state = CharacterMoveState {
            prev_jump_held: true,
            ..default()
        };
        for step in 0..5 {
            assert!(
                !update_jump(&mut state, false, true, step as f32 * 0.016),
                "held jump fired mid-air on step {step}"
            );
        }
    }

    #[test]
    fn held_jump_lifts_off_on_press_and_repeats_on_floor_contact() {
        use avian3d::prelude::{Collider, MoveAndSlide, PhysicsPlugins, RigidBody, SpatialQueryFilter};
        use bevy::ecs::system::RunSystemOnce;
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            1.0 / 60.0,
        )));
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(20.0, 1.0, 20.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        app.finish();
        app.cleanup();
        app.update();
        app.update();
        app.world_mut()
            .run_system_once(|move_and_slide: MoveAndSlide| {
                let mut state = CharacterMoveState::default();
                let collider = Collider::cuboid(0.56, 1.4, 0.3276);
                let filter = SpatialQueryFilter::default();
                let mut center = Vec3::Y * 0.72;
                let mut velocity = Vec3::ZERO;
                let mut jumps = 0;
                let mut last_ground_y = 0.0;
                for step in 0..90 {
                    let output = character_move(
                        center,
                        velocity,
                        0.0,
                        &mut state,
                        &CharacterMoveParams {
                            wish_direction: Vec2::ZERO,
                            jump_held: step >= 8,
                            speed: DEFAULT_WALK_SPEED,
                            jump_power: 14.0,
                            gravity: DEFAULT_PLAYER_GRAVITY,
                            speed_response: SpeedResponse::Linear,
                            dt: 1.0 / 60.0,
                            elapsed: step as f32 / 60.0,
                        },
                        &collider,
                        &move_and_slide,
                        &filter,
                        None,
                    );
                    center.y = output.position_y.unwrap();
                    velocity = output.velocity;
                    if step == 7 {
                        assert!(output.grounded);
                        last_ground_y = center.y;
                    } else if step == 8 {
                        assert!(output.jumped);
                        assert!(center.y > last_ground_y);
                    } else if step > 8 {
                        assert!(!output.grounded);
                    }
                    if output.jumped {
                        jumps += 1;
                        if jumps == 2 {
                            assert!((center.y - last_ground_y).abs() < 0.001);
                            break;
                        }
                    }
                }
                assert_eq!(jumps, 2);
            })
            .unwrap();
    }
