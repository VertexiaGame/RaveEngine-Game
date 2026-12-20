use crate::studio::tools::*;
use bevy::prelude::*;
use bevy_egui::egui;

    fn marquee_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<Pointer<Press>>();
        app.init_resource::<HoverState>();
        app.init_resource::<DragState>();
        app.init_resource::<PartDragState>();
        app.init_resource::<MarqueeState>();
        app.init_resource::<CanvasContextMenu>();
        app.init_resource::<crate::studio::ui::EditorViewport>();
        app.init_resource::<Selection>();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<bevy_egui::EguiUserTextures>();
        let window = app
            .world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow, bevy_egui::PrimaryEguiContext))
            .id();
        let context = app.world_mut().get_mut::<bevy_egui::EguiContext>(window).unwrap().get_mut().clone();
        let mut viewport = app.world_mut().resource_mut::<crate::studio::ui::EditorViewport>();
        for _ in 0..2 {
            let _ = context.run_ui(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))),
                events: vec![egui::Event::PointerMoved(egui::pos2(10.0, 10.0))],
                ..default()
            }, |ui| {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    viewport.draw(ui);
                });
            });
        }
        set_cursor(&mut app, Vec2::new(10.0, 10.0));
        app.add_systems(Update, handle_marquee_selection);
        app
    }

    fn set_cursor(app: &mut App, pos: Vec2) {
        let mut query = app.world_mut().query::<&mut Window>();
        for mut window in query.iter_mut(app.world_mut()) {
            window.set_cursor_position(Some(pos));
        }
    }

    fn marquee_snapshot(app: &mut App) -> (bool, Option<Vec2>, Option<Vec2>) {
        let state = app.world().resource::<MarqueeState>();
        (state.active, state.start_pos, state.current_pos)
    }

    #[test]
    fn one_empty_canvas_click_clears_the_selection_without_a_pick_hit() {
        let mut app = marquee_test_app();
        let entity = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Selection>().replace_entities(vec![entity]);

        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear_just_pressed(MouseButton::Left);
        mouse.release(MouseButton::Left);
        app.update();

        assert!(app.world().resource::<Selection>().entities.is_empty());
    }

    #[test]
    fn part_drag_requires_both_a_hold_and_pointer_movement() {
        use crate::common::game::bricks::components::Brick;
        use crate::common::game::physics::PhysicsSimulationState;
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::{backend::HitData, pointer::{Location, PointerId}};
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = marquee_test_app();
        app.init_resource::<PhysicsSimulationState>()
            .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
            .add_message::<Pointer<Click>>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)))
            .add_systems(Update, (select_brick, handle_part_drag_start).chain());
        let part = app.world_mut().spawn((Brick, Transform::IDENTITY)).id();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.world_mut().write_message(Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None { width: 400, height: 400 },
                position: Vec2::new(10.0, 10.0),
            },
            Press { button: PointerButton::Primary, hit: HitData::new(part, 1.0, None, None), count: 1 },
            part,
        ));
        app.update();
        assert_eq!(app.world().resource::<Selection>().entity, Some(part));
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear_just_pressed(MouseButton::Left);
        set_cursor(&mut app, Vec2::new(20.0, 10.0));
        app.update();
        assert!(!app.world().resource::<PartDragState>().active);
        set_cursor(&mut app, Vec2::new(10.0, 10.0));
        for _ in 0..3 {
            app.update();
        }
        assert!(!app.world().resource::<PartDragState>().active);
        set_cursor(&mut app, Vec2::new(20.0, 10.0));
        app.update();
        assert!(app.world().resource::<PartDragState>().active);
    }

    #[test]
    fn marquee_clears_when_gizmo_drag_starts() {
        let mut app = marquee_test_app();

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear_just_pressed(MouseButton::Left);
        let (active, start, _) = marquee_snapshot(&mut app);
        assert!(!active);
        assert_eq!(start, Some(Vec2::new(10.0, 10.0)));

        set_cursor(&mut app, Vec2::new(100.0, 100.0));
        app.update();
        let (active, _, current) = marquee_snapshot(&mut app);
        assert!(active);
        assert_eq!(current, Some(Vec2::new(100.0, 100.0)));

        app.world_mut().resource_mut::<DragState>().active = true;
        set_cursor(&mut app, Vec2::new(150.0, 150.0));
        app.update();
        let (active, start, current) = marquee_snapshot(&mut app);
        assert!(!active);
        assert_eq!(start, None);
        assert_eq!(current, None);

        app.world_mut().resource_mut::<DragState>().active = false;
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        let (active, start, current) = marquee_snapshot(&mut app);
        assert!(!active);
        assert_eq!(start, None);
        assert_eq!(current, None);
        assert!(app.world().resource::<Selection>().entities.is_empty());
    }

    #[test]
    fn marquee_does_not_start_when_hovering_gizmo() {
        let mut app = marquee_test_app();
        let gizmo = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<HoverState>()
            .hovered_gizmo = Some(gizmo);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let (active, start, current) = marquee_snapshot(&mut app);
        assert!(!active);
        assert_eq!(start, None);
        assert_eq!(current, None);
    }

    #[test]
    fn marquee_pending_cancelled_when_hovering_gizmo_before_threshold() {
        let mut app = marquee_test_app();

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear_just_pressed(MouseButton::Left);
        let (_, start, _) = marquee_snapshot(&mut app);
        assert_eq!(start, Some(Vec2::new(10.0, 10.0)));

        let gizmo = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<HoverState>()
            .hovered_gizmo = Some(gizmo);
        set_cursor(&mut app, Vec2::new(100.0, 100.0));
        app.update();
        let (active, start, current) = marquee_snapshot(&mut app);
        assert!(!active);
        assert_eq!(start, None);
        assert_eq!(current, None);
    }

    #[test]
    fn marquee_active_continues_over_gizmo() {
        let mut app = marquee_test_app();

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear_just_pressed(MouseButton::Left);

        set_cursor(&mut app, Vec2::new(100.0, 100.0));
        app.update();
        let (active, _, _) = marquee_snapshot(&mut app);
        assert!(active);

        let gizmo = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<HoverState>()
            .hovered_gizmo = Some(gizmo);
        set_cursor(&mut app, Vec2::new(120.0, 120.0));
        app.update();
        let (active, _, current) = marquee_snapshot(&mut app);
        assert!(active);
        assert_eq!(current, Some(Vec2::new(120.0, 120.0)));
    }

#[test]
fn escape_restores_transforms_for_both_drag_types() {
    for gizmo_drag in [true, false] {
        let mut app = App::new();
        app.add_message::<Pointer<DragEnd>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<DragState>()
            .init_resource::<PartDragState>()
            .init_resource::<UndoRedoHistory>()
            .add_systems(Update, (handle_drag_end, handle_part_drag_end).chain());

        let original = Transform::from_xyz(1.0, 2.0, 3.0);
        let entity = app.world_mut().spawn(Transform::from_scale(Vec3::splat(2.0))).id();
        let starts = vec![DragStartData {
            entity,
            local_transform: original,
            world_translation: original.translation,
            world_rotation: original.rotation,
            world_scale: original.scale,
            world_half_extents: Vec3::ONE,
            base_extents: Vec3::ONE,
            parent_global: None,
            sound_volume: None,
        }];
        if gizmo_drag {
            *app.world_mut().resource_mut::<DragState>() = DragState {
                active: true,
                start_entities: starts,
                ..default()
            };
        } else {
            *app.world_mut().resource_mut::<PartDragState>() = PartDragState {
                active: true,
                start_entities: starts,
                ..default()
            };
        }

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Escape);
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.press(MouseButton::Left);
        mouse.release(MouseButton::Left);
        app.update();

        assert_eq!(app.world().get::<Transform>(entity), Some(&original));
        assert!(!app.world().resource::<DragState>().active);
        assert!(!app.world().resource::<PartDragState>().active);
        assert!(app.world().resource::<UndoRedoHistory>().undo_stack.is_empty());
    }
}

#[test]
fn build_edit_actions_share_clipboard_and_exclude_editor_entities_from_select_all() {
    use crate::common::game::bricks::components::Brick;
    use crate::common::game::physics::PhysicsSimulationState;
    use crate::studio::ui::CopiedEntityBuffer;

    let mut app = App::new();
    app.add_message::<StudioEditAction>()
        .init_resource::<Selection>()
        .init_resource::<UndoRedoHistory>()
        .init_resource::<CopiedEntityBuffer>()
        .init_resource::<PhysicsSimulationState>()
        .init_resource::<DragState>()
        .init_resource::<PartDragState>()
        .add_systems(Update, handle_studio_edit_actions);
    let source = app.world_mut().spawn((Name::new("Part"), Transform::IDENTITY, Brick)).id();
    app.world_mut().spawn((Name::new("Studio helper"), Transform::IDENTITY));

    app.world_mut().write_message(StudioEditAction::SelectAll);
    app.update();
    assert_eq!(app.world().resource::<Selection>().entities, vec![source]);

    app.world_mut().write_message(StudioEditAction::Copy);
    app.world_mut().write_message(StudioEditAction::Paste);
    app.update();
    let pasted = app.world().resource::<Selection>().entity.unwrap();
    assert_ne!(pasted, source);
    assert_eq!(app.world().get::<Name>(pasted).unwrap().as_str(), "Part - Copy");
    assert_eq!(app.world().resource::<UndoRedoHistory>().undo_stack.len(), 1);
}
