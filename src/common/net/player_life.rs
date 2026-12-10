use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const PLAYER_SPAWN_POSITION: Vec3 = Vec3::new(0.0, 5.0, 0.0);
const MAX_PLAYER_HEALTH: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerHealthState {
    Alive,
    Dead,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerLife {
    health: f32,
    max_health: f32,
    generation: u32,
    spawn_position: Vec3,
}

impl Default for PlayerLife {
    fn default() -> Self {
        Self {
            health: MAX_PLAYER_HEALTH,
            max_health: MAX_PLAYER_HEALTH,
            generation: 0,
            spawn_position: PLAYER_SPAWN_POSITION,
        }
    }
}

impl PlayerLife {
    pub fn health(&self) -> f32 {
        self.health
    }

    pub fn max_health(&self) -> f32 {
        self.max_health
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    pub fn state(&self) -> PlayerHealthState {
        if self.health == 0.0 {
            PlayerHealthState::Dead
        } else {
            PlayerHealthState::Alive
        }
    }

    pub fn is_alive(&self) -> bool {
        self.state() == PlayerHealthState::Alive
    }

    pub fn accepts_input(&self, generation: u32) -> bool {
        self.generation == generation && self.is_alive()
    }

    pub(crate) fn set_health(&mut self, value: f32) {
        if self.is_alive() && !value.is_nan() {
            self.health = bounded_health(value, self.max_health);
        }
    }

    pub(crate) fn set_max_health(&mut self, value: f32) {
        if !value.is_nan() {
            self.max_health = bounded_health(value, MAX_PLAYER_HEALTH);
            self.health = self.health.min(self.max_health);
        }
    }

    pub fn spawn_position(&self) -> Vec3 {
        self.spawn_position
    }

    pub(crate) fn at_spawn(spawn_position: Vec3) -> Self {
        Self { spawn_position, ..Self::default() }
    }

    pub(crate) fn respawn(&mut self, spawn_position: Vec3) {
        *self = Self {
            generation: self.generation.wrapping_add(1),
            ..Self::at_spawn(spawn_position)
        };
    }
}

fn bounded_health(value: f32, max: f32) -> f32 {
    if value <= 0.0 || max == 0.0 {
        0.0
    } else {
        value.clamp(1.0, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_stays_in_range_and_dead_life_requires_respawn() {
        let mut life = PlayerLife::default();
        life.set_max_health(f32::INFINITY);
        life.set_health(f32::NAN);
        assert_eq!(life.health(), 100.0);
        life.set_max_health(25.0);
        assert_eq!(life.health(), 25.0);
        life.set_health(0.1);
        assert_eq!(life.health(), 1.0);
        life.set_health(f32::NEG_INFINITY);
        life.set_health(50.0);
        assert_eq!(life.state(), PlayerHealthState::Dead);
        assert!(!life.accepts_input(0));
        life.respawn(crate::common::net::player_life::PLAYER_SPAWN_POSITION);
        assert_eq!(life.health(), 100.0);
        assert_eq!(life.max_health(), 100.0);
        assert!(!life.accepts_input(0));
        assert!(life.accepts_input(1));
    }
}
