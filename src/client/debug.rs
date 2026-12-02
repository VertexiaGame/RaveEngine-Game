use super::components::*;
use super::mode::*;
use super::state::*;
use crate::common::game::bricks::components::{Brick, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::studs;
use crate::common::game::bricks::studs::{StudsAssets, StudsExtension};
use crate::common::game::physics::PhysicsSimulationState;
use crate::common::net::components::NetworkTransform;
use avian3d::prelude::*;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::Ref;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

#[cfg(debug_assertions)]
pub(crate) fn debug_cameras(
    query: Query<(
        Entity,
        &Camera,
        Option<&bevy::camera::RenderTarget>,
        Option<&Name>,
        Option<&bevy::camera_controller::free_camera::FreeCamera>,
        Option<&crate::client::player::PlayerCamera>,
    )>,
    mut last_log: Local<f32>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs();
    if now - *last_log < 1.0 {
        return;
    }
    *last_log = now;
    for (entity, camera, target_opt, name_opt, free_opt, player_opt) in &query {
        let name = name_opt.map(|n| n.as_str()).unwrap_or("No Name");
        let camera_type = if free_opt.is_some() {
            "FreeCamera"
        } else if player_opt.is_some() {
            "PlayerCamera"
        } else {
            "Other"
        };
        let has_egui = match target_opt {
            Some(bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary)) => {
                "PrimaryWindow"
            }
            Some(_) => "OtherTarget",
            None => "None",
        };
        info!(
            "CAMERA_DEBUG: Entity {:?} ({}) - type={}, active={}, order={}, clear_color={:?}, target={}",
            entity, name, camera_type, camera.is_active, camera.order, camera.clear_color, has_egui
        );
    }
}

#[cfg(debug_assertions)]
pub(crate) fn debug_players(
    query: Query<
        (
            Entity,
            Option<&Predicted>,
            Option<&Interpolated>,
            Option<&Replicate>,
            Option<&LocalPlayer>,
            &Transform,
        ),
        With<crate::common::net::components::Player>,
    >,
    mut last_log: Local<f32>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs();
    if now - *last_log < 1.0 {
        return;
    }
    *last_log = now;
    for (entity, pred, interp, rep, local, transform) in &query {
        info!(
            "DEBUG_PLAYERS: {:?}: pred={} interp={} repl={} local={} pos={:?}",
            entity,
            pred.is_some(),
            interp.is_some(),
            rep.is_some(),
            local.is_some(),
            transform.translation,
        );
    }
}

