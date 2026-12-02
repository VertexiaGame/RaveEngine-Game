use crate::studio::tools::*;
use bevy::prelude::*;
    use crate::studio::tools::*;

    fn marquee_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<Pointer<Press>>();
        app.init_resource::<HoverState>();
        app.init_resource::<DragState>();
        app.init_resource::<PartDragState>();
        app.init_resource::<MarqueeState>();
        app.init_resource::<Selection>();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.init_resource::<bevy_egui::EguiUserTextures>();
        let window = app
            .world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow))
            .id();
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(10.0, 10.0)));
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
