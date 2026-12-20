use crate::common::game::bricks::components::{
    Brick, BrickPhysics, BrickShape, BrickShapeComponent, SpawnLocation,
};
use crate::common::game::movement::{PLAYER_HALF_DEPTH, PLAYER_HALF_HEIGHT, PLAYER_HALF_WIDTH};
use crate::common::net::player_life::{PLAYER_SPAWN_POSITION, PlayerLife};
use crate::scripting::ecs::{DetachedInstance, WorkspaceRoot};
use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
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
    solid_bricks: Query<
        'w,
        's,
        (
            Entity,
            &'static Transform,
            &'static BrickShapeComponent,
            &'static BrickPhysics,
        ),
        (With<Brick>, Without<PlayerLife>, Without<DetachedInstance>),
    >,
    parents: Query<'w, 's, &'static ChildOf>,
    workspace: Query<'w, 's, (), With<WorkspaceRoot>>,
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
    fn world_affine(&self, entity: Entity, local: &Transform) -> Affine3A {
        // Read current transforms even if a script moved the part this frame.
        let mut affine = local.compute_affine();
        let mut ancestor = entity;
        while let Ok(parent) = self.parents.get(ancestor) {
            ancestor = parent.parent();
            if let Ok(transform) = self.transforms.get(ancestor) {
                affine = transform.compute_affine() * affine;
            }
            if self.workspace.contains(ancestor) {
                break;
            }
        }
        affine
    }

    fn active(&self, entity: Entity, map_root: bool) -> bool {
        is_in_workspace(
            entity,
            map_root,
            |entity| self.parents.get(entity).ok().map(ChildOf::parent),
            |entity| self.workspace.contains(entity),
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

            let affine = self.world_affine(entity, local);
            let center = Vec3::from(affine.translation);
            let half = shape.shape.base_half_extents_world();
            let top = world_half_extents(affine, half).y;
            let position = center + Vec3::Y * (top + PLAYER_HALF_HEIGHT + SPAWN_CLEARANCE);
            position
                .is_finite()
                .then_some((position, affine, half, shape.shape))
        };

        let mut rng = rand::rng();
        let choice = preferred
            .and_then(|entity| self.spawns.get(entity).ok())
            .and_then(eligible)
            .or_else(|| self.spawns.iter().filter_map(eligible).choose(&mut rng));
        let Some((center, affine, half, shape)) = choice else {
            return PLAYER_SPAWN_POSITION;
        };
        let mut candidate = center;
        if shape == BrickShape::Block
            && affine.matrix3.x_axis.y.abs() * half.x < 0.001
            && affine.matrix3.z_axis.y.abs() * half.z < 0.001
        {
            // Leave room for the player collider at any pad yaw.
            let inset = PLAYER_HALF_WIDTH.hypot(PLAYER_HALF_DEPTH);
            for (axis, extent) in [
                (affine.matrix3.x_axis, half.x),
                (affine.matrix3.z_axis, half.z),
            ] {
                let range = extent * axis.length() - inset;
                if range > 0.0 {
                    let horizontal = Vec3::new(axis.x, 0.0, axis.z).normalize_or_zero();
                    candidate += horizontal * rng.random_range(-range..range);
                }
            }
        }

        let solid_bounds = self.solid_bricks.iter()
            .filter(|(_, _, _, physics)| physics.player_can_collide)
            .filter_map(|(entity, local, shape, _)| {
                let world = self.world_affine(entity, local);
                let center = Vec3::from(world.translation);
                let half = world_half_extents(world, shape.shape.base_half_extents_world());
                (center.is_finite() && half.is_finite()).then_some((center - half, center + half))
            });
        let mut blocked = false;
        let mut center_obstacles = Vec::new();
        for (min, max) in solid_bounds {
            if overlaps_spawn_column(candidate, min, max)
                && min.y < candidate.y + PLAYER_HALF_HEIGHT
                && max.y > candidate.y - PLAYER_HALF_HEIGHT
            {
                blocked = true;
            }
            if overlaps_spawn_column(center, min, max) && max.y > center.y - PLAYER_HALF_HEIGHT {
                center_obstacles.push((min.y, max.y));
            }
        }
        if !blocked {
            return candidate;
        }

        // Prefer the center to an obstructed random point. Clear the top of
        // stacked parts until the entire player fits in the next gap.
        center_obstacles.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut position = center;
        for (bottom, top) in center_obstacles {
            if bottom >= position.y + PLAYER_HALF_HEIGHT {
                break;
            }
            position.y = position.y.max(top + PLAYER_HALF_HEIGHT + SPAWN_CLEARANCE);
        }
        position
    }
}

const SPAWN_CLEARANCE: f32 = 0.02;

fn world_half_extents(affine: Affine3A, half: Vec3) -> Vec3 {
    (affine.matrix3.x_axis.abs() * half.x
        + affine.matrix3.y_axis.abs() * half.y
        + affine.matrix3.z_axis.abs() * half.z)
        .into()
}

fn overlaps_spawn_column(position: Vec3, min: Vec3, max: Vec3) -> bool {
    position.x + PLAYER_HALF_WIDTH > min.x
        && position.x - PLAYER_HALF_WIDTH < max.x
        && position.z + PLAYER_HALF_DEPTH > min.z
        && position.z - PLAYER_HALF_DEPTH < max.z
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
