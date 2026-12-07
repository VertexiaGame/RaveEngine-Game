use super::components::*;
use crate::common::game::movement::{
    ClientMoveClaim, MoveValidationConfig, PlayerMovementPlan, VALIDATION_VIOLATION_LOG_THRESHOLD,
    ValidatedMove, validate_client_move,
};
use crate::common::net::player_life::PlayerLife;
use crate::common::net::messages::PlayerMoveMessage;
use crate::server::ClientPlayerMap;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::time::Instant;

pub fn handle_sound_requests(
    mut receivers: Query<(
        Entity,
        &RemoteId,
        &mut MessageReceiver<crate::common::net::messages::PlayerSoundRequest>,
    )>,
    player_map: Res<ClientPlayerMap>,
    players: Query<(&Transform, &PlayerLife)>,
    mut broadcasters: Query<(
        Entity,
        &mut MessageSender<crate::common::net::messages::PlayerSoundBroadcast>,
    )>,
    mut cooldowns: ResMut<PlayerSoundCooldowns>,
) {
    let now = Instant::now();
    let step_cooldown = std::time::Duration::from_secs_f64(
        crate::common::game::sounds::SERVER_STEP_MIN_INTERVAL_SECS,
    );
    let jump_cooldown = std::time::Duration::from_secs_f64(
        crate::common::game::sounds::SERVER_JUMP_MIN_INTERVAL_SECS,
    );
    for (client_entity, remote_id, mut receiver) in receivers.iter_mut() {
        let client_id = remote_id.0.to_bits();
        let Some(&player_entity) = player_map.0.get(&client_id) else {
            for _ in receiver.receive() {}
            continue;
        };
        let Ok((transform, life)) = players.get(player_entity) else {
            for _ in receiver.receive() {}
            continue;
        };
        let position = transform.translation;
        if !position.is_finite() {
            for _ in receiver.receive() {}
            continue;
        }
        for request in receiver.receive() {
            if !life.accepts_input(request.generation) {
                continue;
            }
            let (last_step, last_jump) = cooldowns
                .0
                .get(&client_id)
                .copied()
                .unwrap_or((None, None));
            let allowed = match request.kind {
                crate::common::net::messages::PlayerSoundKind::StepStart => last_step
                    .map_or(true, |last| now.duration_since(last) >= step_cooldown),
                crate::common::net::messages::PlayerSoundKind::StepStop => true,
                crate::common::net::messages::PlayerSoundKind::Jump => last_jump
                    .map_or(true, |last| now.duration_since(last) >= jump_cooldown),
            };
            if !allowed {
                continue;
            }
            let entry = cooldowns.0.entry(client_id).or_insert((None, None));
            match request.kind {
                crate::common::net::messages::PlayerSoundKind::StepStart => entry.0 = Some(now),
                crate::common::net::messages::PlayerSoundKind::StepStop => {}
                crate::common::net::messages::PlayerSoundKind::Jump => entry.1 = Some(now),
            }
            let broadcast = crate::common::net::messages::PlayerSoundBroadcast {
                generation: request.generation,
                kind: request.kind,
                position,
                source_client_id: client_id,
            };
            for (sender_entity, mut sender) in broadcasters.iter_mut() {
                if sender_entity == client_entity {
                    continue;
                }
                let _ = sender.send::<crate::common::net::messages::GameChannel>(
                    broadcast,
                );
            }
        }
    }
}
