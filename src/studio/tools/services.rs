use bevy::prelude::*;
use std::sync::RwLock;

#[derive(Resource, Clone, Debug, Reflect)]
#[reflect(Resource)]
pub struct PlayersService {
    pub speed: f32,
    pub jump_power: f32,
    pub gravity: f32,
    pub speed_response: crate::common::game::movement::SpeedResponse,
    pub friction: f32,
    pub bounciness: f32,
}

impl Default for PlayersService {
    fn default() -> Self {
        Self {
            speed: 16.0 * 0.28,
            jump_power: 50.0 * 0.28,
            gravity: crate::common::game::movement::DEFAULT_PLAYER_GRAVITY,
            speed_response: crate::common::game::movement::SpeedResponse::Linear,
            friction: 0.0,
            bounciness: 0.0,
        }
    }
}

pub static SHARED_PLAYERS_SERVICE: RwLock<PlayersService> = RwLock::new(PlayersService {
    speed: 16.0 * 0.28,
    jump_power: 50.0 * 0.28,
    gravity: 186.9 * 0.28,
    speed_response: crate::common::game::movement::SpeedResponse::Linear,
    friction: 0.0,
    bounciness: 0.0,
});
