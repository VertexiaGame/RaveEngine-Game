use crate::common::game::movement::{PlayerMovementPlan, ValidatedMove};
use crate::common::net::components::NetworkTransform;
use crate::common::net::messages::ResetCharacterRequest;
use crate::common::net::player_life::PlayerLife;
use super::spawn::{RespawnLocation, SpawnLocations};
use crate::server::ClientPlayerMap;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::*;
use std::time::{Duration, Instant};

const RESPAWN_DELAY: Duration = Duration::from_secs(5);
const VOID_HEIGHT: f32 = -500.0 * 0.28;

#[derive(Clone, Copy)]
pub(crate) struct HealthChange {
    pub health: f32,
    pub died: bool,
}

#[derive(Component, Default)]
pub(crate) struct HealthChanges(pub Vec<HealthChange>);

pub(crate) enum HealthAction {
    SetHealth(f32),
    SetMaxHealth(f32),
    Damage(f32),
}

impl HealthChanges {
    pub(crate) fn apply(&mut self, life: &mut Mut<PlayerLife>, action: HealthAction) {
        let previous = **life;
        let mut next = previous;
        let max_assigned = match action {
            HealthAction::SetMaxHealth(value) => {
                next.set_max_health(value);
                !value.is_nan()
            }
            HealthAction::SetHealth(value) => {
                next.set_health(value);
                false
            }
            HealthAction::Damage(amount) => {
                next.set_health(next.health() - amount);
                false
            }
        };
        life.set_if_neq(next);
        if max_assigned || next.health() != previous.health() {
            self.0.push(HealthChange {
                health: next.health(),
                died: previous.is_alive() && !next.is_alive(),
            });
        }
    }
}

#[derive(Component, Default)]
pub(crate) struct PlayerLifeClock {
    respawn_at: Option<Duration>,
    regen_elapsed: f32,
}

pub(crate) fn handle_reset_character(
    mut receivers: Query<(&RemoteId, &mut MessageReceiver<ResetCharacterRequest>)>,
    map: Res<ClientPlayerMap>,
    mut players: Query<(&mut PlayerLife, &mut HealthChanges)>,
) {
    for (remote, mut receiver) in &mut receivers {
        let player = map.0.get(&remote.0.to_bits()).copied();
        for request in receiver.receive() {
            if let Some(player) = player
                && let Ok((mut life, mut changes)) = players.get_mut(player)
                && life.accepts_input(request.generation)
            {
                changes.apply(&mut life, HealthAction::SetHealth(0.0));
            }
        }
    }
}

pub(crate) fn tick_player_life(
    mut commands: Commands,
    time: Res<Time>,
    spawn_locations: SpawnLocations,
    mut players: Query<(
        Entity,
        &mut PlayerLife,
        &mut PlayerLifeClock,
        &mut HealthChanges,
        &mut PlayerMovementPlan,
        &mut super::ServerMoveState,
        &mut Transform,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut NetworkTransform,
        Option<&RespawnLocation>,
    )>,
) {
    for (
        entity,
        mut life,
        mut clock,
        mut changes,
        mut plan,
        mut movement,
        mut transform,
        mut position,
        mut rotation,
        mut velocity,
        mut network,
        preferred,
    ) in &mut players
    {
        if life.is_alive() && position.0.y < VOID_HEIGHT {
            changes.apply(&mut life, HealthAction::SetHealth(0.0));
        }
        if life.is_alive() {
            if life.health() < life.max_health() {
                clock.regen_elapsed += time.delta_secs();
                let seconds = clock.regen_elapsed.floor();
                if seconds >= 1.0 {
                    clock.regen_elapsed -= seconds;
                    let health = life.health() + life.max_health() * 0.01 * seconds;
                    changes.apply(&mut life, HealthAction::SetHealth(health));
                }
            } else {
                clock.regen_elapsed = 0.0;
            }
            continue;
        }

        match clock.respawn_at {
            None => {
                clock.respawn_at = Some(time.elapsed() + RESPAWN_DELAY);
                *plan = PlayerMovementPlan::default();
                *velocity = LinearVelocity::ZERO;
                commands.entity(entity).insert(ColliderDisabled);
            }
            Some(at) if time.elapsed() >= at => {
                let spawn_position = spawn_locations.select(preferred.map(|preferred| preferred.0));
                life.respawn(spawn_position);
                *clock = PlayerLifeClock::default();
                *movement = super::ServerMoveState {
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
                };
                *transform = Transform::from_translation(spawn_position);
                position.0 = spawn_position;
                rotation.0 = Quat::IDENTITY;
                *velocity = LinearVelocity::ZERO;
                *network = NetworkTransform {
                    translation: spawn_position,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                    velocity: Vec3::ZERO,
                    teleport_epoch: network.teleport_epoch.wrapping_add(1),
                };
                commands.entity(entity).remove::<ColliderDisabled>();
            }
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::net::player_life::PLAYER_SPAWN_POSITION;
    use crate::common::net::player_life::PlayerHealthState;

    fn setup() -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .add_systems(Update, tick_player_life);
        let player = app
            .world_mut()
            .spawn((
                PlayerLife::default(),
                PlayerLifeClock::default(),
                HealthChanges::default(),
                PlayerMovementPlan {
                    velocity: Vec3::X,
                    ..default()
                },
                super::super::ServerMoveState::default(),
                Transform::from_xyz(0.0, 9.0, 0.0),
                Position(Vec3::Y * 9.0),
                Rotation(Quat::from_rotation_y(0.3)),
                LinearVelocity(Vec3::X),
                NetworkTransform::default(),
            ))
            .id();
        (app, player)
    }

    fn advance(app: &mut App, time: Duration) {
        app.world_mut().resource_mut::<Time>().advance_by(time);
        app.update();
    }

    #[test]
    fn player_life_regenerates_only_while_alive_and_respawns_after_five_seconds() {
        let (mut app, player) = setup();
        let mut query = app
            .world_mut()
            .query::<(&mut PlayerLife, &mut HealthChanges)>();
        let (mut life, mut changes) = query.get_mut(app.world_mut(), player).unwrap();
        changes.apply(&mut life, HealthAction::Damage(25.0));
        advance(&mut app, Duration::from_secs(2));
        assert_eq!(
            app.world().get::<PlayerLife>(player).unwrap().health(),
            77.0
        );

        let (mut life, mut changes) = query.get_mut(app.world_mut(), player).unwrap();
        changes.apply(&mut life, HealthAction::Damage(100.0));
        changes.apply(&mut life, HealthAction::Damage(100.0));
        changes.apply(&mut life, HealthAction::SetHealth(100.0));
        advance(&mut app, Duration::ZERO);
        assert!(app.world().get::<ColliderDisabled>(player).is_some());
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec3::ZERO
        );
        assert_eq!(
            app.world()
                .get::<PlayerMovementPlan>(player)
                .unwrap()
                .velocity,
            Vec3::ZERO
        );
        assert_eq!(
            app.world()
                .get::<HealthChanges>(player)
                .unwrap()
                .0
                .iter()
                .filter(|change| change.died)
                .count(),
            1
        );
        advance(&mut app, RESPAWN_DELAY - Duration::from_millis(1));
        assert_eq!(
            app.world().get::<PlayerLife>(player).unwrap().state(),
            PlayerHealthState::Dead
        );
        advance(&mut app, Duration::from_millis(1));

        let world = app.world();
        let life = world.get::<PlayerLife>(player).unwrap();
        assert!(life.accepts_input(1));
        assert!(!life.accepts_input(0));
        assert_eq!(life.health(), 100.0);
        assert!(world.get::<ColliderDisabled>(player).is_none());
        assert_eq!(
            world.get::<Position>(player).unwrap().0,
            PLAYER_SPAWN_POSITION
        );
        assert_eq!(
            world.get::<Transform>(player).unwrap().translation,
            PLAYER_SPAWN_POSITION
        );
        assert_eq!(
            world.get::<NetworkTransform>(player).unwrap().translation,
            PLAYER_SPAWN_POSITION
        );
        assert_eq!(
            world
                .get::<super::super::ServerMoveState>(player)
                .unwrap()
                .last
                .unwrap()
                .position,
            PLAYER_SPAWN_POSITION
        );
    }

    #[test]
    fn respawn_uses_current_enabled_spawn_location() {
        use crate::common::game::bricks::components::SpawnLocation;
        use crate::server::player::spawn::MapSpawnLocation;

        let (mut app, player) = setup();
        let world = app.world_mut();
        let preferred = world.spawn((
            MapSpawnLocation,
            SpawnLocation { enabled: false },
            Transform::from_xyz(100.0, 4.0, 200.0),
        )).id();
        world.entity_mut(player).insert(RespawnLocation(preferred));
        world.spawn((
            SpawnLocation::default(),
            Transform::from_xyz(9.0, 4.0, 9.0),
        ));
        world.spawn((
            MapSpawnLocation,
            SpawnLocation::default(),
            Transform::from_xyz(20.0, 4.0, -30.0).with_scale(Vec3::splat(0.25)),
        ));
        world.get_mut::<PlayerLife>(player).unwrap().set_health(0.0);
        app.update();
        advance(&mut app, RESPAWN_DELAY);

        let world = app.world();
        let destination = world.get::<PlayerLife>(player).unwrap().spawn_position();
        assert_eq!(destination.xz(), Vec2::new(20.0, -30.0));
        assert!(destination.y > 4.7);
        assert_eq!(world.get::<Position>(player).unwrap().0, destination);
        assert_eq!(world.get::<NetworkTransform>(player).unwrap().translation, destination);

        app.world_mut().get_mut::<SpawnLocation>(preferred).unwrap().enabled = true;
        app.world_mut().get_mut::<PlayerLife>(player).unwrap().set_health(0.0);
        app.update();
        advance(&mut app, RESPAWN_DELAY);
        let destination = app.world().get::<PlayerLife>(player).unwrap().spawn_position();
        assert!((destination.x - 100.0).abs() < 1.0 && (destination.z - 200.0).abs() < 1.0);
    }

    #[test]
    fn respawn_clears_a_spawn_pad_embedded_in_stacked_bricks() {
        use crate::common::game::bricks::components::{Brick, BrickPhysics, BrickShapeComponent, SpawnLocation};
        use crate::common::game::movement::PLAYER_HALF_HEIGHT;
        use crate::server::player::spawn::MapSpawnLocation;

        let (mut app, player) = setup();
        let world = app.world_mut();
        let pad = world.spawn((MapSpawnLocation, SpawnLocation::default(), Transform::IDENTITY)).id();
        world.entity_mut(player).insert(RespawnLocation(pad));
        for y in [0.0, 2.8, 10.0] {
            world.spawn((
                Brick,
                BrickShapeComponent::default(),
                BrickPhysics::default(),
                Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::splat(10.0)),
            ));
        }
        world.get_mut::<PlayerLife>(player).unwrap().set_health(0.0);
        app.update();
        advance(&mut app, RESPAWN_DELAY);

        let destination = app.world().get::<PlayerLife>(player).unwrap().spawn_position();
        assert_eq!(destination.xz(), Vec2::ZERO);
        assert!((destination.y - (4.2 + PLAYER_HALF_HEIGHT + 0.02)).abs() < 1e-5);
    }

    #[test]
    fn player_life_kills_void_falls_and_does_not_respawn_disconnected_players() {
        let (mut app, player) = setup();
        app.world_mut().get_mut::<Position>(player).unwrap().0.y = VOID_HEIGHT - 1.0;
        app.update();
        assert_eq!(app.world().get::<PlayerLife>(player).unwrap().health(), 0.0);
        app.world_mut().despawn(player);
        advance(&mut app, RESPAWN_DELAY);
        assert_eq!(
            app.world_mut()
                .query::<&PlayerLife>()
                .iter(app.world())
                .count(),
            0
        );
    }
}
