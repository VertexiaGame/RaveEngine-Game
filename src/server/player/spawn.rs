use crate::common::game::bricks::components::{BrickShapeComponent, SpawnLocation};
use crate::common::game::movement::PLAYER_HALF_HEIGHT;
use crate::common::net::player_life::PLAYER_SPAWN_POSITION;
use crate::common::net::player_life::PlayerLife;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use rand::RngExt;
use rand::seq::IteratorRandom;
use std::collections::HashSet;

/// Map parts at the ECS root represent direct children of Workspace.
#[derive(Component)]
pub(crate) struct MapSpawnLocation;

#[derive(Component)]
pub(crate) struct RespawnLocation(pub Entity);

#[derive(SystemParam)]
pub(crate) struct SpawnLocations<'w, 's> {
    spawns: Query<
        'w,
        's,
        (
            Entity,
            &'static SpawnLocation,
            &'static BrickShapeComponent,
            &'static Transform,
            Has<MapSpawnLocation>,
        ),
        Without<PlayerLife>,
    >,
    transforms: Query<'w, 's, &'static Transform, Without<PlayerLife>>,
    parents: Query<'w, 's, &'static ChildOf>,
    names: Query<'w, 's, &'static Name>,
}

pub(crate) fn is_in_workspace(
    mut entity: Entity,
    map_root: bool,
    mut parent: impl FnMut(Entity) -> Option<Entity>,
    mut is_workspace: impl FnMut(Entity) -> bool,
) -> bool {
    let Some(first) = parent(entity) else {
        return map_root;
    };
    entity = first;
    let mut visited = HashSet::new();
    while !is_workspace(entity) {
        if !visited.insert(entity) {
            return false;
        }
        let Some(next) = parent(entity) else {
            return false;
        };
        entity = next;
    }
    true
}

impl SpawnLocations<'_, '_> {
    fn active(&self, entity: Entity, map_root: bool) -> bool {
        is_in_workspace(
            entity,
            map_root,
            |entity| self.parents.get(entity).ok().map(ChildOf::parent),
            |entity| {
                self.names
                    .get(entity)
                    .is_ok_and(|name| name.as_str() == "Workspace")
            },
        )
    }

    pub fn select(&self, preferred: Option<Entity>) -> Vec3 {
        let eligible = |(entity, spawn, shape, local, map_root): (
            Entity,
            &SpawnLocation,
            &BrickShapeComponent,
            &Transform,
            bool,
        )| {
            if !spawn.enabled || !self.active(entity, map_root) {
                return None;
            }

            // Read current transforms even if a script moved the spawn this frame.
            let mut affine = local.compute_affine();
            let mut ancestor = entity;
            while let Ok(parent) = self.parents.get(ancestor) {
                ancestor = parent.parent();
                if let Ok(transform) = self.transforms.get(ancestor) {
                    affine = transform.compute_affine() * affine;
                }
                if self
                    .names
                    .get(ancestor)
                    .is_ok_and(|name| name.as_str() == "Workspace")
                {
                    break;
                }
            }
            let center = Vec3::from(affine.translation);
            let half = shape.shape.base_half_extents_world();
            let top = affine.matrix3.x_axis.y.abs() * half.x
                + affine.matrix3.y_axis.y.abs() * half.y
                + affine.matrix3.z_axis.y.abs() * half.z;
            let position = center + Vec3::Y * (top + PLAYER_HALF_HEIGHT + 0.02);
            position
                .is_finite()
                .then_some((position, affine, half, shape.shape))
        };

        let mut rng = rand::rng();
        let choice = preferred
            .and_then(|entity| self.spawns.get(entity).ok())
            .and_then(eligible)
            .or_else(|| self.spawns.iter().filter_map(eligible).choose(&mut rng));
        let Some((mut position, affine, half, shape)) = choice else {
            return PLAYER_SPAWN_POSITION;
        };
        if shape == crate::common::game::bricks::components::BrickShape::Block
            && affine.matrix3.x_axis.y.abs() < 0.001
            && affine.matrix3.z_axis.y.abs() < 0.001
        {
            // Leave room for the character's feet near the edges of a flat pad.
            use crate::common::game::movement::PLAYER_HALF_WIDTH;
            for (axis, extent) in [
                (affine.matrix3.x_axis, half.x),
                (affine.matrix3.z_axis, half.z),
            ] {
                let range = extent * axis.length() - PLAYER_HALF_WIDTH;
                if range > 0.0 {
                    position += Vec3::from(axis.normalize()) * rng.random_range(-range..range);
                }
            }
        }
        position
    }
}

pub(crate) fn sync_workspace_spawn_locations(
    mut commands: Commands,
    locations: SpawnLocations,
    bodies: Query<(
        Has<lightyear::prelude::Replicate>,
        Has<avian3d::prelude::RigidBodyDisabled>,
    )>,
) {
    use avian3d::prelude::RigidBodyDisabled;
    use lightyear::prelude::Replicate;

    for (entity, _, _, _, map_root) in &locations.spawns {
        let Ok((replicates, disabled)) = bodies.get(entity) else {
            continue;
        };
        if locations.active(entity, map_root) {
            if !replicates {
                commands.entity(entity).insert(Replicate::default());
            }
            if disabled {
                commands.entity(entity).remove::<RigidBodyDisabled>();
            }
        } else {
            if replicates {
                commands.entity(entity).remove::<Replicate>();
            }
            if !disabled {
                commands.entity(entity).insert(RigidBodyDisabled);
            }
        }
    }
}
