use super::components::*;
use super::mode::*;
use super::state::*;
use crate::common::game::bricks::components::Brick;
use crate::common::net::components::NetworkTransform;
use crate::common::net::player_life::PlayerLife;
use bevy::ecs::change_detection::Ref;
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;
use lightyear::prelude::*;

pub(crate) fn sample_interpolated(buffer: &RemoteInterpBuffer, target: f64) -> Option<RemoteSample> {
    if buffer.samples.is_empty() {
        return None;
    }
    if buffer.samples.len() == 1 || target <= buffer.samples[0].time {
        return buffer.samples.front().copied();
    }
    for i in 0..buffer.samples.len() - 1 {
        let a = buffer.samples[i];
        let b = buffer.samples[i + 1];
        if a.translation.distance_squared(b.translation) > 25.0 {
            return Some(b);
        }
        if target >= a.time && target <= b.time {
            let t = if b.time > a.time {
                ((target - a.time) / (b.time - a.time)) as f32
            } else {
                1.0
            };
            return Some(RemoteSample {
                time: target,
                translation: a.translation.lerp(b.translation, t),
                rotation: a.rotation.slerp(b.rotation, t),
                scale: a.scale.lerp(b.scale, t),
            });
        }
    }
    buffer.samples.back().copied()
}

pub(crate) fn interpolate_remote_transforms(
    changed: Query<
        (Entity, Ref<NetworkTransform>, Option<&PlayerLife>),
        (
            Without<LocalPlayer>,
            Without<Replicate>,
            With<Transform>,
            Or<(Changed<NetworkTransform>, Changed<PlayerLife>)>,
        ),
    >,
    mut transforms: Query<
        (&mut Transform, &NetworkTransform, Option<&super::detectors::LocalDragPose>),
        (With<NetworkTransform>, Without<LocalPlayer>, Without<Replicate>),
    >,
    mut buffers: Local<EntityHashMap<RemoteInterpBuffer>>,
    stats: Res<ReplicationStats>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs_f64();
    let adaptive_delay = remote_interpolation_delay(&stats);
    let target_time = now - adaptive_delay;
    let prune_before = now - REMOTE_INTERP_MAX_BUFFER_SECS;

    buffers.retain(|_, buffer| {
        while let Some(front) = buffer.samples.front() {
            if front.time < prune_before {
                buffer.samples.pop_front();
            } else {
                break;
            }
        }
        !buffer.samples.is_empty() && now - buffer.last_seen < REMOTE_INTERP_MAX_AGE_SECS
    });

    for (entity, net_transform, life) in &changed {
        let buffer = buffers.entry(entity).or_default();
        let generation = life.map(PlayerLife::generation);
        let respawned = buffer.generation.is_some() && buffer.generation != generation;
        buffer.generation = generation;
        if !respawned && !net_transform.is_changed() {
            continue;
        }
        if respawned {
            buffer.samples.clear();
        }
        buffer.last_seen = now;
        buffer.samples.push_back(RemoteSample {
            time: now,
            translation: life.filter(|_| respawned).map_or(net_transform.translation, PlayerLife::spawn_position),
            rotation: if respawned { Quat::IDENTITY } else { net_transform.rotation },
            scale: net_transform.scale,
        });
    }

    for (&entity, buffer) in buffers.iter() {
        let Some(sample) = sample_interpolated(buffer, target_time) else {
            continue;
        };
        let Ok((mut transform, network, local_drag)) = transforms.get_mut(entity) else {
            continue;
        };
        if local_drag.is_some_and(|pose| pose.0 == *network) {
            continue;
        }
        if transform.translation != sample.translation
            || transform.rotation != sample.rotation
            || transform.scale != sample.scale
        {
            transform.translation = sample.translation;
            transform.rotation = sample.rotation;
            transform.scale = sample.scale;
        }
    }
}

pub(crate) fn remote_interpolation_delay(stats: &ReplicationStats) -> f64 {
    (stats.inter_arrival_ema * 2.0 + stats.jitter.as_secs_f64())
        .clamp(REMOTE_INTERP_MIN_DELAY_SECS, REMOTE_INTERP_MAX_DELAY_SECS)
}

pub(crate) fn sync_network_transforms_to_client(
    mut query: Query<
        (&NetworkTransform, &mut Transform, Option<&super::detectors::LocalDragPose>),
        (
            Without<Replicate>,
            Without<crate::common::net::components::Player>,
            Without<Brick>,
        ),
    >,
) {
    for (net_transform, mut transform, local_drag) in &mut query {
        if local_drag.is_some_and(|pose| pose.0 == *net_transform) {
            continue;
        }
        if transform.translation == net_transform.translation
            && transform.rotation == net_transform.rotation
            && transform.scale == net_transform.scale
        {
            continue;
        }
        transform.translation = net_transform.translation;
        transform.scale = net_transform.scale;
        transform.rotation = net_transform.rotation;
    }
}

pub(crate) fn update_replication_stats(
    connected: Query<&PingManager, With<Connected>>,
    confirmed_players: Query<Ref<NetworkTransform>, With<crate::common::net::components::Player>>,
    mut stats: ResMut<ReplicationStats>,
    time: Res<Time>,
    mut last_log: Local<f32>,
) {
    let now = time.elapsed_secs_f64();
    if confirmed_players.iter().any(|transform| transform.is_changed()) {
        if let Some(prev) = stats.last_change {
            let delta = now - prev;
            if (0.001..=REMOTE_INTERP_MAX_DELAY_SECS).contains(&delta) {
                stats.inter_arrival_ema = stats.inter_arrival_ema * 0.9 + delta * 0.1;
            }
        }
        stats.last_change = Some(now);
    }

    for ping in &connected {
        stats.rtt = ping.rtt();
        stats.jitter = ping.jitter();
        if now as f32 - *last_log >= 3.0 {
            *last_log = now as f32;
            info!(
                "PING: {:.1} ms (jitter: {:.1} ms)",
                stats.rtt.as_secs_f64() * 1000.0,
                stats.jitter.as_secs_f64() * 1000.0
            );
        }
    }
}

pub(crate) fn hide_confirmed_player_visuals(
    predicted_interpolated_query: Query<
        &crate::common::net::components::Player,
        Or<(With<Predicted>, With<Interpolated>)>,
    >,
    mut confirmed_query: Query<
        (&crate::common::net::components::Player, &mut Visibility),
        (
            Without<Predicted>,
            Without<Interpolated>,
            Without<Replicate>,
        ),
    >,
    mut cached_ids: Local<std::collections::HashSet<u64>>,
) {
    cached_ids.clear();
    for player in predicted_interpolated_query.iter() {
        cached_ids.insert(player.client_id);
    }

    for (conf_player, mut visibility) in &mut confirmed_query {
        if cached_ids.contains(&conf_player.client_id) {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        } else {
            if *visibility != Visibility::Inherited {
                *visibility = Visibility::Inherited;
            }
        }
    }
}

pub(crate) fn update_avatar_visual_lod(
    camera_query: Query<&GlobalTransform, With<crate::client::player::PlayerCamera>>,
    local_player_query: Query<
        (),
        (
            With<LocalPlayer>,
            With<crate::common::net::components::Player>,
        ),
    >,
    player_query: Query<&GlobalTransform, With<crate::common::net::components::Player>>,
    mut visual_query: Query<(&PlayerVisualChild, &mut Visibility), Without<UniqueLocalMaterial>>,
) {
    let Some(camera_transform) = camera_query.iter().next() else {
        return;
    };
    for (visual_child, mut visibility) in &mut visual_query {
        if local_player_query.get(visual_child.parent).is_ok() {
            continue;
        }
        let Ok(player_transform) = player_query.get(visual_child.parent) else {
            continue;
        };
        let distance = camera_transform
            .translation()
            .distance(player_transform.translation());
        let target = if distance > REMOTE_AVATAR_HIDE_DISTANCE {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != target {
            *visibility = target;
        }
    }
}
