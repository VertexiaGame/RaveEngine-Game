use bevy::prelude::*;

#[derive(Default, States, Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum ToolState {
    #[default]
    None,
    Move,
    Size,
    Rotate,
}

#[derive(Default, States, Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum OnboardingState {
    #[default]
    TemplateSelection,
    BasicInfo,
    Login,
    Inactive,
}

#[derive(Resource, Default)]
pub struct Selection {
    pub entity: Option<Entity>,
    pub entities: Vec<Entity>,
    pub workspace_selected: bool,
    pub players_selected: bool,
    pub lighting_selected: bool,
}

impl Selection {
    pub(crate) fn replace_entities(&mut self, entities: Vec<Entity>) {
        *self = Self {
            entity: entities.first().copied(),
            entities,
            ..default()
        };
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DragStartData {
    pub entity: Entity,
    pub local_transform: Transform,
    pub world_translation: Vec3,
    pub world_rotation: Quat,
    pub world_scale: Vec3,
    pub world_half_extents: Vec3,
    pub base_extents: Vec3,
    pub parent_global: Option<Transform>,
    pub sound_volume: Option<f32>,
}

#[derive(Resource, Default)]
pub struct DragState {
    pub active: bool,
    pub gizmo_entity: Option<Entity>,
    pub(crate) tool_bounds: Option<crate::studio::gizmos::ToolBounds>,
    pub start_cursor: Option<Vec2>,
    pub start_rotation_angle: Option<f32>,
    pub(crate) group_rotation: Option<GroupRotation>,
    pub accumulated_displacement: f32,
    pub accumulated_rotation: f32,
    pub applied_rotation: f32,
    pub start_entities: Vec<DragStartData>,
}

#[derive(Clone, Copy)]
pub(crate) struct GroupRotation {
    pub pivot: Vec3,
    pub axis: Vec3,
}

#[derive(Resource, Default)]
pub struct PartDragState {
    pub active: bool,
    pub dragged_entity: Option<Entity>,
    pub start_entities: Vec<DragStartData>,
}

pub(crate) const PART_DRAG_THRESHOLD_PX: f32 = 5.0;

#[derive(Resource, Default)]
pub struct HoverState {
    pub hovered_gizmo: Option<Entity>,
}

#[derive(Resource, Default)]
pub struct CanvasContextMenu {
    pub entity: Option<Entity>,
    pub position: Option<Vec2>,
}

#[derive(Resource, Default)]
pub struct MarqueeState {
    pub active: bool,
    pub start_pos: Option<Vec2>,
    pub current_pos: Option<Vec2>,
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct SnapConfig {
    pub enabled: bool,
    pub distance: f32,
    pub rotation_angle: f32,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            distance: 1.0,
            rotation_angle: 15.0,
        }
    }
}
