use bevy::prelude::*;
use crate::common::game::movement::ValidatedMove;
use std::time::Instant;

#[derive(Resource, Default)]
pub struct ChatCooldowns(pub std::collections::HashMap<u64, Instant>);

#[derive(Resource, Default)]
pub struct PlayerSoundCooldowns(pub std::collections::HashMap<u64, (Option<Instant>, Option<Instant>)>);

#[derive(Component)]
pub struct ServerMoveState {
    pub last: Option<ValidatedMove>,
    pub budget: f32,
    pub violations: u32,
    pub last_move_at: Option<Instant>,
}

impl Default for ServerMoveState {
    fn default() -> Self {
        Self {
            last: None,
            budget: 0.0,
            violations: 0,
            last_move_at: None,
        }
    }
}
