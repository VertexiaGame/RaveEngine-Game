use super::components::*;
use crate::common::game::movement::{
    ClientMoveClaim, MoveValidationConfig, PlayerMovementPlan, VALIDATION_VIOLATION_LOG_THRESHOLD,
    ValidatedMove, validate_client_move,
};
use crate::common::net::components::{NetworkTransform, Player};
use crate::common::net::messages::PlayerMoveMessage;
use crate::server::ClientPlayerMap;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::time::Instant;

pub fn handle_chat_messages(
    mut receivers: Query<(
        Entity,
        &RemoteId,
        &mut MessageReceiver<crate::common::net::messages::ChatSendMessage>,
    )>,
    player_map: Res<ClientPlayerMap>,
    players: Query<&Player>,
    mut broadcasters: Query<&mut MessageSender<crate::common::net::messages::ChatBroadcastMessage>>,
    mut cooldowns: ResMut<ChatCooldowns>,
) {
    let now = Instant::now();
    let cooldown = std::time::Duration::from_secs_f64(
        crate::common::net::messages::CHAT_COOLDOWN_SECS,
    );
    for (client_entity, remote_id, mut receiver) in receivers.iter_mut() {
        let client_id = remote_id.0.to_bits();
        let Some(&player_entity) = player_map.0.get(&client_id) else {
            for _ in receiver.receive() {}
            continue;
        };
        let Ok(player) = players.get(player_entity) else {
            for _ in receiver.receive() {}
            continue;
        };
        let username = player.username.clone();
        for incoming in receiver.receive() {
            let Some(text) = crate::common::net::messages::sanitize_chat_text(&incoming.text)
            else {
                continue;
            };
            if let Some(last) = cooldowns.0.get(&client_id) {
                if now.duration_since(*last) < cooldown {
                    continue;
                }
            }
            cooldowns.0.insert(client_id, now);
            let broadcast = crate::common::net::messages::ChatBroadcastMessage {
                username: username.clone(),
                text: text.clone(),
            };
            for mut sender in broadcasters.iter_mut() {
                let _ = sender.send::<crate::common::net::messages::GameChannel>(
                    broadcast.clone(),
                );
            }
            info!("CHAT {}: {}", username, text);
            let _ = client_entity;
        }
    }
}
