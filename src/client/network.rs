use super::components::*;
use super::mode::*;
use super::state::*;
use crate::common::game::bricks::components::{Brick, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::studs;
use crate::common::game::bricks::studs::{StudsAssets, StudsExtension};
use crate::common::game::physics::PhysicsSimulationState;
use crate::common::net::components::NetworkTransform;
use crate::common::net::player_life::PlayerLife;
use avian3d::prelude::*;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::Ref;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

pub(crate) fn on_client_connected(
    trigger: On<Add, Connected>,
    query: Query<&LocalId>,
    mut commands: Commands,
) {
    debug!(
        "on_client_connected observer triggered for entity: {:?}",
        trigger.entity
    );
    if let Ok(local_id) = query.get(trigger.entity) {
        let client_id = local_id.0.to_bits();
        info!(
            "Client connected successfully! Mapped Local Client ID: {}",
            client_id
        );
        commands.insert_resource(LocalClientId(client_id));
    } else {
        warn!("on_client_connected failed: LocalId component missing on target entity");
    }
}

pub(crate) fn on_player_added(
    trigger: On<Add, crate::common::net::components::Player>,
    mut commands: Commands,
    query: Query<(
        Option<&Predicted>,
        Option<&Interpolated>,
        Option<&Replicate>,
    )>,
    player_query: Query<&crate::common::net::components::Player>,
    local_client_id: Option<Res<LocalClientId>>,
) {
    let entity = trigger.entity;
    let (pred, interp, rep) = query
        .get(entity)
        .map(|(p, i, r)| (p.is_some(), i.is_some(), r.is_some()))
        .unwrap_or((false, false, false));
    info!(
        "PLAYER ADDED OBSERVER: {:?} (predicted={}, interpolated={}, replicated={})",
        entity, pred, interp, rep
    );
    if rep {
        return;
    }
    commands.entity(entity).insert(NeedsCharacterVisuals);

    if let Ok(player) = player_query.get(entity) {
        let is_local = local_client_id.map_or(false, |local| local.0 == player.client_id);
        if !is_local {
            commands.entity(entity).insert((
                RigidBody::Static,
                Collider::cuboid(2.0 * 0.28, 5.0 * 0.28, 1.17 * 0.28),
                CollisionLayers::from_bits(0b0010, 0b0011),
            ));
        }
    }
}

pub(crate) fn on_player_removed(
    trigger: On<Remove, crate::common::net::components::Player>,
    mut commands: Commands,
) {
    debug!(
        "CLIENT PLAYER REMOVED: {:?}, performing recursive despawn of children",
        trigger.entity
    );
    if let Ok(mut entity_cmd) = commands.get_entity(trigger.entity) {
        entity_cmd.despawn();
    }
}

pub(crate) fn send_player_moves(
    local_query: Query<
        (
            &Position,
            &LinearVelocity,
            &crate::common::game::movement::PlayerMovementPlan,
            &LocalInterpState,
            Option<&PlayerLife>,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
    camera_query: Query<&crate::client::player::CameraSettings, With<crate::client::player::PlayerCamera>>,
    mut sender_query: Query<&mut MessageSender<crate::common::net::messages::PlayerMoveMessage>>,
    mut last_sent: Local<
        Option<(
            crate::common::net::messages::PlayerMoveMessage,
            std::time::Instant,
        )>,
    >,
) {
    let Some((position, lin_vel, plan, interp, life)) = local_query.iter().next() else {
        return;
    };
    if life.is_some_and(|life| !life.is_alive()) {
        return;
    }
    let Some(camera_settings) = camera_query.iter().next() else {
        return;
    };
    let Some(mut sender) = sender_query.iter_mut().next() else {
        return;
    };

    let message = crate::common::net::messages::PlayerMoveMessage {
        generation: life.map_or(0, PlayerLife::generation),
        position: position.0,
        velocity: lin_vel.0,
        grounded: plan.grounded,
        yaw: camera_settings.yaw,
        in_first_person: camera_settings.current_distance <= 0.6,
        in_shift_lock: camera_settings.shift_lock,
        teleport_epoch: interp.teleport_epoch, // send the epoch that matches the local position
    };

    let now = std::time::Instant::now();
    let send = match &*last_sent {
        Some((last, at)) => {
            *last != message || now.duration_since(*at) >= std::time::Duration::from_millis(100)
        }
        None => true,
    };
    if send {
        *last_sent = Some((message.clone(), now));
        let _ = sender.send::<crate::common::net::messages::InputChannel>(message);
    }
}

pub(crate) fn send_hello_message(
    mut commands: Commands,
    mut client_query: Query<
        (
            Entity,
            &mut MessageSender<crate::common::net::messages::HelloMessage>,
        ),
        (With<Connected>, Without<HelloSent>),
    >,
    ukey_res: Option<Res<crate::client::ClientUkey>>,
) {
    let Some(ukey) = ukey_res else {
        return;
    };
    if ukey.0.is_empty() {
        return;
    }
    for (entity, mut sender) in &mut client_query {
        info!("Sending HelloMessage with ukey to server...");
        let _ = sender.send::<crate::common::net::messages::GameChannel>(
            crate::common::net::messages::HelloMessage {
                ukey: ukey.0.clone(),
            },
        );
        commands.entity(entity).insert(HelloSent);
    }
}

pub(crate) fn handle_chat_broadcast(
    mut receivers: Query<&mut MessageReceiver<crate::common::net::messages::ChatBroadcastMessage>>,
    mut chat: ResMut<crate::client::ui::chat_container::ChatContState>,
) {
    for mut receiver in &mut receivers {
        for broadcast in receiver.receive() {
            let Some(text) =
                crate::common::net::messages::sanitize_chat_text(&broadcast.text)
            else {
                continue;
            };
            if broadcast.username.trim().is_empty() {
                continue;
            }
            chat.push_entry(broadcast.username.clone(), text);
        }
    }
}

pub(crate) fn handle_kick_message(
    mut commands: Commands,
    mut receivers: Query<(
        Entity,
        &mut MessageReceiver<crate::common::net::messages::KickMessage>,
    )>,
) {
    for (entity, mut receiver) in &mut receivers {
        for kick in receiver.receive() {
            warn!("KICKED from server! Reason: {}", kick.reason);
            commands.trigger(lightyear::prelude::client::Disconnect { entity });
        }
    }
}

pub(crate) fn handle_auth_success(
    mut receivers: Query<&mut MessageReceiver<crate::common::net::messages::AuthSuccessMessage>>,
    mut local_username: ResMut<crate::client::ui::chat_container::LocalUsername>,
) {
    for mut receiver in &mut receivers {
        for success in receiver.receive() {
            info!(
                "Successfully authenticated! User ID: {}, Username: {}",
                success.uid, success.username
            );
            local_username.0 = success.username.clone();
        }
    }
}
