use crate::client::{LocalInterpState, LocalPlayer, LocalPredictionState};
use crate::common::game::movement::PlayerMovementPlan;
use crate::common::net::player_life::PlayerLife;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::Replicate;

#[derive(Component)]
pub(crate) struct AppliedPlayerLife {
    generation: u32,
    alive: bool,
}

pub(crate) fn apply_player_life(
    mut commands: Commands,
    mut prediction: ResMut<LocalPredictionState>,
    mut players: Query<
        (
            Entity,
            &PlayerLife,
            Option<&AppliedPlayerLife>,
            Option<(
                &LocalPlayer,
                &mut Transform,
                &mut Position,
                &mut Rotation,
                &mut LinearVelocity,
                &mut LocalInterpState,
                &mut PlayerMovementPlan,
            )>,
        ),
        (
            With<crate::common::net::components::Player>,
            Without<Replicate>,
        ),
    >,
) {
    for (entity, life, previous, local) in &mut players {
        let alive = life.is_alive();
        let generation = life.generation();
        if previous
            .is_some_and(|previous| previous.alive == alive && previous.generation == generation)
        {
            continue;
        }
        let mut entity = commands.entity(entity);
        entity.insert(AppliedPlayerLife { generation, alive });
        if alive {
            entity.remove::<ColliderDisabled>();
        } else {
            entity.insert(ColliderDisabled);
        }
        if let Some((
            _,
            mut transform,
            mut position,
            mut rotation,
            mut velocity,
            mut interp,
            mut plan,
        )) = local
        {
            *prediction = LocalPredictionState::default();
            *plan = PlayerMovementPlan::default();
            *interp = LocalInterpState {
                teleport_epoch: interp.teleport_epoch,
                ..default()
            };
            if previous.is_some_and(|previous| previous.generation != generation) {
                *transform = Transform::from_translation(life.spawn_position());
                position.0 = life.spawn_position();
                rotation.0 = Quat::IDENTITY;
                *velocity = LinearVelocity::ZERO;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::net::components::Player;

    #[test]
    fn player_life_clears_client_movement_and_repositions_on_respawn() {
        let mut app = App::new();
        let displaced = Vec3::new(8.0, 2.0, -6.0);
        let player = app
            .world_mut()
            .spawn((
                Player::default(),
                PlayerLife::default(),
                LocalPlayer,
                Transform::from_translation(displaced),
                Position(displaced),
                Rotation(Quat::from_rotation_y(1.0)),
                LinearVelocity(Vec3::X),
                LocalInterpState {
                    initialized: true,
                    ..default()
                },
                PlayerMovementPlan {
                    velocity: Vec3::X,
                    ..default()
                },
            ))
            .id();
        app.init_resource::<LocalPredictionState>()
            .add_systems(PreUpdate, apply_player_life);
        app.update();
        app.world_mut()
            .get_mut::<PlayerMovementPlan>(player)
            .unwrap()
            .velocity = Vec3::X;
        app.world_mut()
            .get_mut::<PlayerLife>(player)
            .unwrap()
            .set_health(0.0);
        app.update();
        assert!(app.world().get::<ColliderDisabled>(player).is_some());
        assert_eq!(app.world().get::<Position>(player).unwrap().0, displaced);
        assert_eq!(
            app.world()
                .get::<PlayerMovementPlan>(player)
                .unwrap()
                .velocity,
            Vec3::ZERO
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec3::X
        );
        let custom_spawn = Vec3::new(24.0, 3.0, -10.0);
        app.world_mut()
            .get_mut::<PlayerLife>(player)
            .unwrap()
            .respawn(custom_spawn);
        app.update();
        assert!(app.world().get::<ColliderDisabled>(player).is_none());
        assert_eq!(
            app.world().get::<Position>(player).unwrap().0,
            custom_spawn
        );
        assert_eq!(
            app.world().get::<Rotation>(player).unwrap().0,
            Quat::IDENTITY
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec3::ZERO
        );
        assert!(
            !app.world()
                .get::<LocalInterpState>(player)
                .unwrap()
                .initialized
        );
    }
}
