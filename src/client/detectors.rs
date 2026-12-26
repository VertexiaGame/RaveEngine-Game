use super::{LocalPlayer, PlaytestState, is_playtesting};
use crate::client::player::{CameraSettings, PlayerCamera};
use crate::common::game::detectors::{ClickDetector, DetectorInput, PointerAction, PointerRay};
use crate::common::net::components::NetworkTransform;
use crate::common::net::{messages::GameChannel, player_life::PlayerLife};
use crate::scripting::plugin::detectors::PointerState;
use avian3d::prelude::SpatialQuery;
use bevy::ecs::system::{SystemParam, SystemState};
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, SystemCursorIcon};
use lightyear::prelude::*;

#[derive(Resource, Default)]
pub(crate) struct DetectorCursor {
    pub icon: Option<SystemCursorIcon>,
    pub asset: Option<u32>,
    pub right_pressed: bool,
    pub gamepad: bool,
}

#[derive(Component)]
pub(crate) struct LocalDragPose(pub NetworkTransform);

#[derive(Default)]
pub(super) struct DetectorPointer {
    player: Option<Entity>,
    pointer: PointerState,
    touch: Option<u64>,
    sent_ray: Option<PointerRay>,
    sent_at: f64,
    mouse_position: Option<Vec2>,
    gamepad_active: bool,
}

#[derive(SystemParam)]
pub(super) struct DetectorInputParams<'w, 's> {
    playtest: Option<Res<'w, PlaytestState>>,
    menu: Res<'w, super::ui::MainMenuState>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    cameras: Query<
        'w,
        's,
        (
            &'static Camera,
            &'static GlobalTransform,
            &'static CameraSettings,
        ),
        With<PlayerCamera>,
    >,
    local_players: Query<'w, 's, (Entity, &'static PlayerLife), With<LocalPlayer>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    touches: Res<'w, Touches>,
    gamepads: Query<'w, 's, &'static Gamepad>,
    contexts: bevy_egui::EguiContexts<'w, 's>,
}

fn project_pointer(
    camera: &Camera,
    transform: &GlobalTransform,
    position: Vec2,
) -> Option<Ray3d> {
    camera.logical_viewport_rect()?.contains(position)
        .then(|| camera.viewport_to_world(transform, position).ok())
        .flatten()
}

fn cursor_position(camera: &Camera, settings: &CameraSettings, cursor: Option<Vec2>) -> Option<Vec2> {
    if settings.shift_lock || settings.current_distance <= 0.6 {
        Some(camera.logical_viewport_rect()?.center())
    } else {
        cursor
    }
}

pub(super) fn sample_mouse_ray(
    playtest: Option<Res<PlaytestState>>,
    players: Query<Entity, With<LocalPlayer>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform, &CameraSettings), With<PlayerCamera>>,
    mut sample: ResMut<crate::scripting::userdata::mouse::CursorRay>,
) {
    use crate::scripting::userdata::{ray::Ray, raycast::STUD};
    sample.0 = (|| {
        if !is_playtesting(playtest) {
            return None;
        }
        let player = players.single().ok()?;
        let (camera, transform, settings) = cameras.single().ok()?;
        let window = windows.single().ok()?;
        if !window.focused {
            return None;
        }
        let cursor = window.cursor_position();
        let position = cursor_position(camera, settings, cursor)?;
        let ray = project_pointer(camera, transform, position)?;
        Some((player, Ray {
            origin: transform.translation() / STUD,
            direction: *ray.direction,
        }))
    })();
}

struct Sample {
    player: Entity,
    generation: u32,
    ray: Option<PointerRay>,
    actions: Vec<PointerAction>,
}

impl DetectorPointer {
    fn read_input(&mut self, input: &mut DetectorInputParams) -> Option<Sample> {
        if !is_playtesting(input.playtest.as_ref().map(Res::clone)) {
            return None;
        }
        let (player, life) = input.local_players.single().ok()?;
        let generation = life.generation();
        let window = input.windows.single().ok()?;
        let (camera, transform, settings) = input.cameras.single().ok()?;
        let blocked = input.menu.visible
            || !window.focused
            || !life.is_alive()
            || (!self.pointer.is_captured()
                && input
                    .contexts
                    .ctx_mut()
                    .is_ok_and(|ctx| ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui()));
        if blocked {
            self.touch = None;
            return Some(Sample {
                player,
                generation,
                ray: None,
                actions: vec![PointerAction::Cancel],
            });
        }
        let rect = camera.logical_viewport_rect()?;
        let cursor = window.cursor_position();
        let mut actions = Vec::new();
        if cursor != self.mouse_position
            || input
                .mouse
                .any_just_pressed([MouseButton::Left, MouseButton::Right])
        {
            self.gamepad_active = false;
        }
        self.mouse_position = cursor;
        let pad = input.gamepads.iter().next();
        if self.gamepad_active && pad.is_none() && self.pointer.is_captured() {
            self.gamepad_active = false;
            return Some(Sample {
                player,
                generation,
                ray: None,
                actions: vec![PointerAction::Cancel],
            });
        }
        self.gamepad_active = pad.is_some_and(|pad| {
            self.gamepad_active
                || pad.just_pressed(GamepadButton::RightTrigger2)
                || pad.left_stick().length_squared() > 0.1
                || pad.right_stick().length_squared() > 0.1
        });
        if self.touch.is_none()
            && let Some(touch) = input.touches.iter_just_pressed().next()
        {
            self.touch = Some(touch.id());
            actions.push(PointerAction::Press);
        }
        let touch = self.touch.is_some();
        let position = if let Some(id) = self.touch {
            if let Some(released) = input.touches.get_released(id) {
                self.touch = None;
                actions.push(PointerAction::Release);
                Some(released.position())
            } else if let Some(pressed) = input.touches.get_pressed(id) {
                Some(pressed.position())
            } else {
                self.touch = None;
                actions.push(PointerAction::Cancel);
                None
            }
        } else {
            let pad_press = self.gamepad_active
                && pad.is_some_and(|pad| pad.just_pressed(GamepadButton::RightTrigger2));
            let pad_release = self.gamepad_active
                && pad.is_some_and(|pad| pad.just_released(GamepadButton::RightTrigger2));
            for (occurred, action) in [
                (
                    input.mouse.just_pressed(MouseButton::Left) || pad_press,
                    PointerAction::Press,
                ),
                (
                    input.mouse.just_pressed(MouseButton::Right),
                    PointerAction::RightPress,
                ),
                (
                    input.mouse.just_released(MouseButton::Left) || pad_release,
                    PointerAction::Release,
                ),
                (
                    input.mouse.just_released(MouseButton::Right),
                    PointerAction::RightRelease,
                ),
            ] {
                if occurred {
                    actions.push(action);
                }
            }
            if self.gamepad_active {
                Some(rect.center())
            } else {
                cursor_position(camera, settings, cursor)
            }
        };
        let modifier = input.keys.pressed(KeyCode::ControlLeft)
            || (self.gamepad_active
                && pad.is_some_and(|pad| pad.pressed(GamepadButton::RightTrigger)));
        let ray = position
            .and_then(|position| {
                let ray = project_pointer(camera, transform, position)?;
                Some(PointerRay {
                    origin: transform.translation(),
                    direction: ray.direction,
                    view: transform.rotation(),
                    modifier,
                    touch,
                })
            });
        if actions.is_empty() {
            actions.push(PointerAction::Move);
        }
        Some(Sample {
            player,
            generation,
            ray,
            actions,
        })
    }
}

pub(super) fn update_detectors(
    world: &mut World,
    mut pointer: Local<DetectorPointer>,
    mut input: Local<Option<SystemState<DetectorInputParams>>>,
    mut spatial: Local<Option<SystemState<SpatialQuery>>>,
) {
    let sample = input
        .get_or_insert_with(|| SystemState::new(world))
        .get_mut(world)
        .ok()
        .and_then(|mut input| pointer.read_input(&mut input));
    let current_player = sample.as_ref().map(|sample| sample.player);
    if pointer.player != current_player {
        if let Some(previous) = pointer.player {
            if pointer.pointer.is_active()
                && let Some(life) = world.get::<PlayerLife>(previous)
            {
                send_input(
                    world,
                    DetectorInput {
                        generation: life.generation(),
                        ray: None,
                        action: PointerAction::Cancel,
                        target: None,
                    },
                );
            }
            pointer.pointer.cancel(world, previous);
        }
        pointer.player = current_player;
        pointer.sent_ray = None;
    }
    if let Some(Sample {
        player,
        generation,
        ray,
        actions,
    }) = sample
    {
        let now = world.resource::<Time>().elapsed_secs_f64();
        for action in actions {
            let previous_hover = pointer.pointer.hover;
            let was_active = pointer.pointer.is_active();
            let mut input = DetectorInput {
                generation,
                ray,
                action,
                target: None,
            };
            input.target = pointer
                .pointer
                .input(world, &mut spatial, player, input, false)
                .filter(|&target| world.get::<Replicated>(target).is_some());
            if !(was_active || pointer.pointer.is_active()) {
                continue;
            }
            let changed = action != PointerAction::Move || previous_hover != pointer.pointer.hover;
            let dragging = pointer.pointer.dragged().is_some()
                && pointer.sent_ray != ray
                && now - pointer.sent_at >= 1.0 / 60.0;
            if changed || dragging {
                send_input(world, input);
                pointer.sent_ray = ray;
                pointer.sent_at = now;
            }
        }
    }
    let dragged = pointer.pointer.dragged();
    let settings = dragged
        .or(pointer.pointer.hover)
        .and_then(|target| world.get::<ClickDetector>(target));
    let icon = settings.map(
        |settings| match (dragged.is_some(), settings.drag.is_some()) {
            (true, _) => SystemCursorIcon::Grabbing,
            (false, true) => SystemCursorIcon::Grab,
            _ => SystemCursorIcon::Pointer,
        },
    );
    let asset = settings.and_then(ClickDetector::cursor_asset);
    *world.resource_mut::<DetectorCursor>() = DetectorCursor {
        icon,
        asset,
        right_pressed: pointer.pointer.right_pressed(),
        gamepad: current_player.is_some() && pointer.gamepad_active,
    };
}

fn send_input(world: &mut World, input: DetectorInput) {
    let mut senders = world.query_filtered::<&mut MessageSender<DetectorInput>, With<Connected>>();
    if let Some(mut sender) = senders.iter_mut(world).next() {
        sender.send::<GameChannel>(input);
    }
}
