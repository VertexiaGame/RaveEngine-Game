use super::components::*;
use crate::common::game::movement::{
    ClientMoveClaim, MoveValidationConfig, PlayerMovementPlan, VALIDATION_VIOLATION_LOG_THRESHOLD,
    ValidatedMove, validate_client_move,
};
use crate::common::net::components::{NetworkTransform, Player};
use crate::common::net::messages::PlayerMoveMessage;
use crate::common::net::player_life::PlayerLife;
use crate::common::net::tool_loadout::ToolLoadout;
use crate::server::ClientPlayerMap;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::time::Instant;

pub(crate) const MAX_PENDING_AUTHS: usize = 64;

pub fn handle_new_client(
    trigger: On<Add, Connected>,
    query: Query<&RemoteId, With<ClientOf>>,
    _players_service_query: Query<
        Entity,
        With<crate::common::net::components::PlayersServiceContainer>,
    >,
) {
    let Ok(remote_id) = query.get(trigger.entity) else {
        warn!(
            "handle_new_client failed: RemoteId missing on entity {:?}",
            trigger.entity
        );
        return;
    };
    let _client_id = remote_id.0.to_bits();
}

pub fn handle_hello_messages(
    mut pending: ResMut<crate::server::PendingAuths>,
    mut auth_pool: ResMut<crate::server::AuthWorkerPool>,
    mut ukeys: ResMut<crate::server::gameserver::ClientUkeyMap>,
    settings: Res<crate::server::ServerSettings>,
    trusted: Res<crate::common::net::auth::PlaytestIdentity>,
    mut receivers: Query<(
        Entity,
        &RemoteId,
        &mut MessageReceiver<crate::common::net::messages::HelloMessage>,
        Option<&ReplicationSender>,
    )>,
) {
    auth_pool.ensure_started(settings.allow_unauthenticated, &trusted);
    for (client_entity, remote_id, mut receiver, rep_sender) in receivers.iter_mut() {
        if rep_sender.is_some() {
            continue;
        }
        let client_id = remote_id.0.to_bits();
        for hello in receiver.receive() {
            if pending.0.contains_key(&client_id) {
                continue;
            }
            if pending.0.len() >= MAX_PENDING_AUTHS {
                warn!(
                    "Pending auth queue full; dropping hello from client {}",
                    client_id
                );
                break;
            }
            ukeys.0.insert(client_id, hello.ukey.clone());
            if !auth_pool.submit(client_id, hello.ukey) {
                ukeys.0.remove(&client_id);
                warn!(
                    "Auth worker queue full; dropping hello from client {}",
                    client_id
                );
                continue;
            }
            debug!(
                "Received HelloMessage from client {}, queued async auth",
                client_id
            );
            pending.0.insert(client_id, client_entity);
        }
    }
}

pub fn handle_auth_results(
    mut commands: Commands,
    mut player_map: ResMut<crate::server::ClientPlayerMap>,
    mut pending: ResMut<crate::server::PendingAuths>,
    mut ukeys: ResMut<crate::server::gameserver::ClientUkeyMap>,
    auth_pool: Res<crate::server::AuthWorkerPool>,
    capacity: Res<crate::server::gameserver::ServerCapacity>,
    identity: Res<crate::server::gameserver::ServerIdentity>,
    reporter: Res<crate::server::gameserver::GameserverReporter>,
    world_gravity: Res<Gravity>,
    spawn_locations: super::spawn::SpawnLocations,
    mut sender_query: Query<&mut MessageSender<crate::common::net::messages::KickMessage>>,
    mut success_sender_query: Query<
        &mut MessageSender<crate::common::net::messages::AuthSuccessMessage>,
    >,
    mut results: Local<
        Vec<(
            u64,
            Result<
                (
                    crate::common::net::auth::ValidateResponse,
                    crate::common::net::avatar::AvatarAppearance,
                ),
                String,
            >,
        )>,
    >,
) {
    auth_pool.drain_results_into(&mut results);

    for (client_id, result) in results.drain(..) {
        let Some(&client_entity) = pending.0.get(&client_id) else {
            continue;
        };
        pending.0.remove(&client_id);
        match result {
            Ok((response, avatar)) => {
                if commands.get_entity(client_entity).is_err() {
                    ukeys.0.remove(&client_id);
                    warn!(
                        "Authentication completed for disconnected client {}, skipping spawn",
                        client_id
                    );
                    continue;
                }
                if player_map.0.len() >= capacity.max_players {
                    ukeys.0.remove(&client_id);
                    warn!(
                        "Server is full ({}/{}), rejecting client {}",
                        player_map.0.len(),
                        capacity.max_players,
                        client_id
                    );
                    if let Ok(mut sender) = sender_query.get_mut(client_entity) {
                        let _ = sender.send::<crate::common::net::messages::GameChannel>(
                            crate::common::net::messages::KickMessage {
                                reason: "Server is full".to_string(),
                            },
                        );
                    }
                    continue;
                }
                if let Ok(mut success_sender) = success_sender_query.get_mut(client_entity) {
                    let _ = success_sender.send::<crate::common::net::messages::GameChannel>(
                        crate::common::net::messages::AuthSuccessMessage {
                            uid: response.uid,
                            username: response.username.clone(),
                        },
                    );
                }

                commands.entity(client_entity).insert(ReplicationSender);

                let shared_cloned = crate::studio::tools::SHARED_PLAYERS_SERVICE
                    .read()
                    .ok()
                    .map(|shared| shared.clone())
                    .unwrap_or_default();
                let (
                    speed,
                    jump_power,
                    player_gravity,
                    speed_response,
                    friction,
                    bounciness,
                ) = (
                    shared_cloned.speed,
                    shared_cloned.jump_power,
                    shared_cloned.gravity_for_world(world_gravity.0),
                    shared_cloned.speed_response,
                    shared_cloned.friction,
                    shared_cloned.bounciness,
                );

                let username = response.username;
                let mut avatar = avatar;
                avatar.uid = response.uid;
                let tool_loadout = ToolLoadout::from_avatar_tool(avatar.tool);
                let spawn_position = spawn_locations.select(None);
                let player_entity = commands
                    .spawn((
                        Name::new(username.clone()),
                        Player {
                            client_id,
                            speed,
                            jump_power,
                            gravity: player_gravity,
                            speed_response,
                            friction,
                            bounciness,
                            username,
                        },
                        avatar,
                        Transform::from_translation(spawn_position),
                        Position(spawn_position),
                        NetworkTransform {
                            translation: spawn_position,
                            rotation: Quat::IDENTITY,
                            scale: Vec3::ONE,
                            velocity: Vec3::ZERO,
                            teleport_epoch: 0,
                        },
                        ControlledBy {
                            owner: client_entity,
                            lifetime: Default::default(),
                        },
                        RigidBody::Kinematic,
                        Collider::cuboid(2.0 * 0.28, 5.0 * 0.28, 1.17 * 0.28),
                        CollisionLayers::from_bits(0b0010, 0b0011),
                        LockedAxes::ROTATION_LOCKED,
                        CustomPositionIntegration,
                        ActiveCollisionHooks::MODIFY_CONTACTS,
                    ))
                    .insert((
                        Friction::new(friction),
                        Restitution::new(bounciness),
                        GravityScale(crate::server::player::gravity_scale_for_avian(
                            player_gravity,
                            world_gravity.0.y.abs(),
                        )),
                        CollidingEntities::default(),
                        SleepingDisabled,
                        ServerMoveState {
                            last_move_at: Some(Instant::now()),
                            last: Some(ValidatedMove {
                                position: spawn_position,
                                velocity: Vec3::ZERO,
                                grounded: false,
                                yaw: 0.0,
                                in_first_person: false,
                                in_shift_lock: false,
                                accepted: true,
                            }),
                            ..default()
                        },
                        PlayerLife::at_spawn(spawn_position),
                        super::life::PlayerLifeClock::default(),
                        super::life::HealthChanges::default(),
                        crate::common::game::movement::PlayerMovementPlan::default(),
                        tool_loadout,
                        Replicate::default(),
                    ))
                    .id();

                info!(
                    "Server successfully spawned player entity {:?} for client {}",
                    player_entity, client_id
                );
                player_map.0.insert(client_id, player_entity);
                if identity.is_managed() {
                    if let Some(ukey) = ukeys.0.get(&client_id).cloned() {
                        if !crate::server::gameserver::is_offline_ukey(&ukey) {
                            reporter.report_join(
                                ukey,
                                crate::server::gameserver::collect_roster(
                                    player_map.0.keys().copied(),
                                    &ukeys.0,
                                ),
                                player_map.0.len(),
                            );
                        }
                    }
                }
            }
            Err(e) => {
                ukeys.0.remove(&client_id);
                warn!(
                    "Authentication failed for client {}: {}. Sending KickMessage...",
                    client_id, e
                );
                if let Ok(mut sender) = sender_query.get_mut(client_entity) {
                    let _ = sender.send::<crate::common::net::messages::GameChannel>(
                        crate::common::net::messages::KickMessage {
                            reason: format!("Authentication failed: {}", e),
                        },
                    );
                }
            }
        }
    }
}

pub fn handle_client_disconnect(
    trigger: On<Remove, Connected>,
    query: Query<&RemoteId, With<ClientOf>>,
    mut player_map: ResMut<ClientPlayerMap>,
    mut pending: ResMut<crate::server::PendingAuths>,
    mut ukeys: ResMut<crate::server::gameserver::ClientUkeyMap>,
    identity: Res<crate::server::gameserver::ServerIdentity>,
    reporter: Res<crate::server::gameserver::GameserverReporter>,
    mut cooldowns: ResMut<ChatCooldowns>,
    mut sound_cooldowns: ResMut<PlayerSoundCooldowns>,
    mut commands: Commands,
) {
    let Ok(remote_id) = query.get(trigger.entity) else {
        return;
    };
    let client_id = remote_id.0.to_bits();
    info!("Client disconnected: {}", client_id);
    pending.0.remove(&client_id);
    cooldowns.0.remove(&client_id);
    sound_cooldowns.0.remove(&client_id);
    let ukey = ukeys.0.remove(&client_id);
    let player_entity = player_map.0.remove(&client_id);
    if let Some(player_entity) = player_entity {
        if commands.get_entity(player_entity).is_ok() {
            commands.entity(player_entity).despawn();
        }
    }
    if identity.is_managed() {
        if let Some(ukey) = ukey {
            if player_entity.is_some() && !crate::server::gameserver::is_offline_ukey(&ukey) {
                reporter.report_leave(
                    ukey,
                    crate::server::gameserver::collect_roster(
                        player_map.0.keys().copied(),
                        &ukeys.0,
                    ),
                    player_map.0.len(),
                );
            }
        }
    }
}
