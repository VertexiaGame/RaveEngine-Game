use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraState};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

#[derive(Component)]
pub struct GizmoCamera;

pub fn setup_studio(
    mut commands: Commands,
    mut egui_global_settings: ResMut<bevy_egui::EguiGlobalSettings>,
    graphics_settings: Res<crate::studio::ui::GraphicsSettings>,
) {
    egui_global_settings.auto_create_primary_context = false;

    let editor_msaa = graphics_settings.effective_msaa();

    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera {
            is_active: false,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            far: 3000.0,
            fov: 80.0f32.to_radians(),
            ..default()
        }),
        editor_msaa,
        graphics_settings.effective_shadow_filter(),
        Transform::from_xyz(-10.0, 10.0, -10.0).looking_at(Vec3::ZERO, Vec3::Y),
        MeshPickingCamera,
        FreeCamera {
            scroll_factor: 0.0,
            ..default()
        },
        DepthPrepass,
        bevy::render::occlusion_culling::OcclusionCulling,
    ));

    if graphics_settings.bloom {
        camera.insert(graphics_settings.bloom_settings());
    }
    if editor_msaa == Msaa::Off {
        camera.insert(bevy::anti_alias::fxaa::Fxaa::default());
    }

    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 1,
            is_active: false,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Tonemapping::None,
        editor_msaa,
        RenderLayers::layer(1),
        GizmoCamera,
    ));

    commands.spawn((
        Camera2d,
        Camera {
            order: 2,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Tonemapping::None,
        RenderLayers::none(),
        bevy_egui::PrimaryEguiContext,
    ));

    commands.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));

    commands.spawn((
        Name::new("Players"),
        crate::common::net::components::PlayersServiceContainer,
    ));

    commands.spawn((
        Name::new("Lighting"),
        crate::common::net::components::LightingServiceContainer,
    ));
}

pub fn apply_studio_camera_settings(
    settings: Res<crate::studio::ui::StudioSettings>,
    mut camera_query: Query<(&mut FreeCamera, &mut Projection)>,
) {
    if !settings.is_changed() {
        return;
    }
    for (mut free_camera, mut projection) in &mut camera_query {
        free_camera.sensitivity = settings.mouse_sensitivity;
        free_camera.walk_speed = settings.camera_speed;
        free_camera.run_speed = settings.camera_speed * 3.0;
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.fov = settings.fov.to_radians();
        }
    }
}

pub fn disable_camera_on_ui_interaction(
    mut camera_query: Query<(&mut FreeCameraState, &mut FreeCamera)>,
    mut contexts: bevy_egui::EguiContexts,
    mut picking_settings: ResMut<bevy::picking::PickingSettings>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    viewport: Res<crate::studio::ui::EditorViewport>,
    onboarding_state: Res<State<crate::studio::tools::OnboardingState>>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut last_cursor_position: Local<Option<Vec2>>,
    mut ui_has_focus: Local<bool>,
) {
    let onboarding_active =
        *onboarding_state.get() != crate::studio::tools::OnboardingState::Inactive;
    let playtesting_active = playtest.map_or(false, |p| p.active);

    let right_mouse_held = mouse_buttons.pressed(MouseButton::Right);
    let right_mouse_released = mouse_buttons.just_released(MouseButton::Right);
    let movement_keys_held = keys.any_pressed([
        KeyCode::KeyW,
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyQ,
        KeyCode::KeyE,
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ]);
    let camera_moving = right_mouse_held || movement_keys_held;

    let ctrl_held = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shortcut_keys_held = keys.any_pressed([
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Numpad1,
        KeyCode::Numpad2,
        KeyCode::Numpad3,
        KeyCode::Numpad4,
        KeyCode::KeyF,
    ]);
    let shortcuts_active = ctrl_held || shortcut_keys_held;

    let mut cursor_moved = false;
    let window = windows.single().ok();
    if let Some(window) = window {
        if let Some(cursor_pos) = window.cursor_position() {
            cursor_moved = last_cursor_position
                .map_or(true, |last| cursor_pos.distance_squared(last) > 0.0001);
            if cursor_moved {
                *last_cursor_position = Some(cursor_pos);
            }
        } else {
            *last_cursor_position = None;
            cursor_moved = true;
        }
    }

    let mouse_buttons_to_check = [
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::Forward,
    ];
    let mouse_pressed = mouse_buttons.any_pressed(mouse_buttons_to_check);

    if let Ok(ctx) = contexts.ctx_mut() {
        let pointer_blocked = !viewport.allows_pointer(ctx)
            || onboarding_active
            || playtesting_active;
        let viewport_active = !onboarding_active
            && !playtesting_active
            && window.is_some_and(|window| {
                window.focused && viewport.physical_bounds(window.physical_size()).is_some()
            });
        if viewport_active && mouse_buttons.any_just_pressed(mouse_buttons_to_check) {
            *ui_has_focus = pointer_blocked;
        }
        for (mut state, mut camera) in &mut camera_query {
            state.enabled = viewport_active
                && !*ui_has_focus
                && !ctx.egui_wants_keyboard_input()
                && (right_mouse_held || !shortcuts_active);
            if !state.enabled {
                state.velocity = Vec3::ZERO;
            }
            let translating = keys.pressed(camera.key_forward) != keys.pressed(camera.key_back)
                || keys.pressed(camera.key_left) != keys.pressed(camera.key_right)
                || keys.pressed(camera.key_up) != keys.pressed(camera.key_down);
            let scroll_factor = if state.enabled && !pointer_blocked && !ctrl_held && translating {
                0.1
            } else {
                0.0
            };
            if camera.scroll_factor != scroll_factor {
                camera.scroll_factor = scroll_factor;
            }
        }
        picking_settings.is_enabled = !pointer_blocked
            && (mouse_buttons.just_pressed(MouseButton::Left)
                || mouse_buttons.just_released(MouseButton::Left)
                || right_mouse_held
                || right_mouse_released
                || (!camera_moving && (cursor_moved || mouse_pressed)));
    }
}

pub fn sync_gizmo_camera(
    camera_query: Query<(&Transform, &Projection, &Camera), (With<Camera3d>, Without<GizmoCamera>)>,
    mut gizmo_camera: Query<(&mut Transform, &mut Projection), With<GizmoCamera>>,
) {
    let mut chosen = None;
    for (trans, proj, cam) in &camera_query {
        if cam.is_active {
            chosen = Some((trans, proj));
            break;
        }
    }
    if chosen.is_none() {
        if let Some((trans, proj, _)) = camera_query.iter().next() {
            chosen = Some((trans, proj));
        }
    }
    if let Some((main_trans, main_proj)) = chosen {
        if let Some((mut gizmo_trans, mut gizmo_proj)) = gizmo_camera.iter_mut().next() {
            *gizmo_trans = *main_trans;
            *gizmo_proj = main_proj.clone();
        }
    }
}

pub(crate) fn sync_editor_viewport(
    viewport: Res<crate::studio::ui::EditorViewport>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mut cameras: Query<
        (&mut Camera, Has<GizmoCamera>),
        (Or<(With<FreeCamera>, With<GizmoCamera>)>, Without<Camera2d>, Without<crate::client::player::PlayerCamera>),
    >,
    player_camera: Query<&Camera, With<crate::client::player::PlayerCamera>>,
    mut overlay: Query<
        &mut Camera,
        (With<Camera2d>, With<bevy_egui::PrimaryEguiContext>, Without<crate::client::player::PlayerCamera>),
    >,
) {
    let window_size = windows.single().map_or(UVec2::ZERO, Window::physical_size);
    let playtesting = playtest.is_some_and(|state| state.active);
    let bounds = (!playtesting).then(|| viewport.physical_bounds(window_size)).flatten();
    let player_camera_active = playtesting && player_camera.iter().any(|camera| camera.is_active);
    for (mut camera, gizmo) in &mut cameras {
        let active = bounds.is_some() || (gizmo && player_camera_active && window_size.min_element() > 0);
        if camera.is_active != active {
            camera.is_active = active;
        }
        let previous = camera.viewport.as_ref().map(|view| (view.physical_position, view.physical_size));
        let next = bounds.as_ref().map(|view| (view.physical_position, view.physical_size));
        if previous != next {
            camera.viewport = bounds.clone();
        }
    }
    if let Ok(mut camera) = overlay.single_mut() {
        let world_clears = bounds.is_some() || player_camera_active;
        if world_clears && !matches!(camera.clear_color, ClearColorConfig::None) {
            camera.clear_color = ClearColorConfig::None;
        } else if !world_clears && !matches!(camera.clear_color, ClearColorConfig::Default) {
            camera.clear_color = ClearColorConfig::Default;
        }
    }
}

pub fn disable_cameras_on_minimization(
    window_query: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut camera_query: Query<(Entity, &mut Camera)>,
    mut previous_active_states: Local<std::collections::HashMap<Entity, bool>>,
) {
    let Ok(window) = window_query.single() else {
        return;
    };
    let is_minimized = window.width() <= 0.0 || window.height() <= 0.0;

    if is_minimized {
        for (entity, mut camera) in &mut camera_query {
            if camera.is_active {
                previous_active_states.insert(entity, true);
                camera.is_active = false;
            }
        }
    } else {
        for (entity, mut camera) in &mut camera_query {
            if let Some(&prev_state) = previous_active_states.get(&entity) {
                if prev_state && !camera.is_active {
                    camera.is_active = true;
                }
            }
        }
        previous_active_states.clear();
    }
}

#[cfg(test)]
#[test]
fn playtest_overlay_clears_during_the_player_camera_handoff() {
    use crate::client::{PlaytestState, player::PlayerCamera};
    use crate::studio::ui::EditorViewport;

    let mut app = App::new();
    app.init_resource::<EditorViewport>()
        .insert_resource(PlaytestState { active: true })
        .add_systems(PostUpdate, sync_editor_viewport);
    app.world_mut().spawn((Window::default(), bevy::window::PrimaryWindow));
    let gizmo = app.world_mut().spawn((Camera3d::default(), GizmoCamera)).id();
    let overlay = app.world_mut().spawn((Camera2d, bevy_egui::PrimaryEguiContext)).id();

    app.update();
    let overlay_clears = |app: &App| {
        matches!(app.world().get::<Camera>(overlay).unwrap().clear_color, ClearColorConfig::Default)
    };
    let gizmo_active = |app: &App| app.world().get::<Camera>(gizmo).unwrap().is_active;
    assert!(overlay_clears(&app));
    assert!(!gizmo_active(&app));

    let player = app.world_mut().spawn((Camera3d::default(), PlayerCamera)).id();
    app.update();
    assert!(!overlay_clears(&app));
    assert!(gizmo_active(&app));

    app.world_mut().despawn(player);
    app.update();
    assert!(overlay_clears(&app));
}
