use crate::common::game::movement::DEFAULT_PLAYER_GRAVITY;
use bevy::prelude::*;
use std::sync::RwLock;

#[derive(Resource, Clone, Debug, PartialEq, Reflect)]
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
            gravity: DEFAULT_PLAYER_GRAVITY,
            speed_response: crate::common::game::movement::SpeedResponse::Linear,
            friction: 0.0,
            bounciness: 0.0,
        }
    }
}

impl PlayersService {
    pub(crate) fn gravity_for_world(&self, world_gravity: Vec3) -> f32 {
        if self.gravity == DEFAULT_PLAYER_GRAVITY && world_gravity.y.is_finite() {
            -world_gravity.y
        } else {
            self.gravity
        }
    }
}

pub static SHARED_PLAYERS_SERVICE: RwLock<PlayersService> = RwLock::new(PlayersService {
    speed: 16.0 * 0.28,
    jump_power: 50.0 * 0.28,
    gravity: DEFAULT_PLAYER_GRAVITY,
    speed_response: crate::common::game::movement::SpeedResponse::Linear,
    friction: 0.0,
    bounciness: 0.0,
});

#[cfg(test)]
#[test]
fn default_player_gravity_follows_the_world_and_custom_values_override_it() {
    let mut service = PlayersService::default();
    assert_eq!(service.gravity_for_world(Vec3::NEG_Y * 20.0), 20.0);
    assert_eq!(service.gravity_for_world(Vec3::ZERO), 0.0);
    service.gravity = 10.0;
    assert_eq!(service.gravity_for_world(Vec3::NEG_Y * 20.0), 10.0);
    assert_eq!(service.gravity_for_world(Vec3::ZERO), 10.0);
}
