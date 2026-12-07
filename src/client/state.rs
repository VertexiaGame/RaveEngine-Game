use bevy::prelude::*;
use crate::common::game::physics::PhysicsSimulationState;

#[derive(Resource, Default)]
pub struct PlaytestState {
    pub active: bool,
}

#[derive(Resource, Default)]
pub(crate) struct StudioPlaytestPhysicsState {
    pub(crate) previous: Option<(PhysicsSimulationState, bool)>,
}

#[derive(Resource)]
pub struct ReplicationStats {
    pub inter_arrival_ema: f64,
    pub rtt: std::time::Duration,
    pub jitter: std::time::Duration,
    pub(crate) last_change: Option<f64>,
}

impl Default for ReplicationStats {
    fn default() -> Self {
        Self {
            inter_arrival_ema: 1.0 / 30.0,
            rtt: std::time::Duration::ZERO,
            jitter: std::time::Duration::ZERO,
            last_change: None,
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct LocalPredictionState {
    pub(crate) movement: crate::common::game::movement::CharacterMoveState,
    pub(crate) server_sample: Option<ServerSample>,
}

#[derive(Clone, Copy)]
pub(crate) struct ServerSample {
    pub(crate) received_at: f64,
    pub(crate) translation: Vec3,
    pub(crate) velocity: Vec3,
}

#[derive(Clone, Copy)]
pub(crate) struct RemoteSample {
    pub(crate) time: f64,
    pub(crate) translation: Vec3,
    pub(crate) rotation: Quat,
    pub(crate) scale: Vec3,
}

#[derive(Default)]
pub(crate) struct RemoteInterpBuffer {
    pub(crate) samples: std::collections::VecDeque<RemoteSample>,
    pub(crate) last_seen: f64,
    pub(crate) generation: Option<u32>,
}

pub(crate) const LOCAL_SERVER_SAMPLE_MAX_AGE: f64 = 1.0;

pub(crate) const LOCAL_SNAP_THRESHOLD: f32 = 1.5;

pub(crate) const REMOTE_INTERP_MIN_DELAY_SECS: f64 = 0.066;

pub(crate) const REMOTE_INTERP_MAX_DELAY_SECS: f64 = 0.2;

pub(crate) const REMOTE_INTERP_MAX_BUFFER_SECS: f64 = 0.3;

pub(crate) const REMOTE_INTERP_MAX_AGE_SECS: f64 = 2.0;

pub const SNAP_SPEED_MARGIN_SECS: f32 = 0.1;

pub(crate) const REMOTE_AVATAR_HIDE_DISTANCE: f32 = 160.0;
