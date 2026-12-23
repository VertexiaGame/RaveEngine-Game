use bevy::prelude::*;
use crate::studio::tools::ToolState;
#[derive(Component)]
pub struct ToolGizmo {
    pub axis: Vec3,
    pub tool: ToolState,
    pub target: Entity,
    pub(crate) tool_bounds: Option<ToolBounds>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ToolBounds {
    pub center: Vec3,
    pub half_extents: Vec3,
}
pub struct GizmoAssets {
    pub(crate) materials: [Handle<StandardMaterial>; 3],
    pub(crate) move_mesh: Handle<Mesh>,
    pub(crate) size_mesh: Handle<Mesh>,
    pub(crate) rotate_mesh: Handle<Mesh>,
    pub(crate) rotate_pick_mesh: Handle<Mesh>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct GizmoConfiguration {
    pub(crate) selected_entity: Option<Entity>,
    pub(crate) tool: ToolState,
    pub(crate) physics_state: crate::common::game::physics::PhysicsSimulationState,
    pub(crate) playtesting: bool,
}
