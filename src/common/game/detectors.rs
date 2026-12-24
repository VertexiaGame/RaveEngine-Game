use bevy::ecs::entity::{EntityMapper, MapEntities};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
pub(crate) struct ClickDetector {
    pub distance: f32,
    pub cursor: String,
    pub drag: Option<DragSettings>,
}

impl Default for ClickDetector {
    fn default() -> Self {
        Self {
            distance: 32.0,
            cursor: String::new(),
            drag: None,
        }
    }
}

impl ClickDetector {
    pub fn new(drag: bool) -> Self {
        Self {
            drag: drag.then(DragSettings::default),
            ..default()
        }
    }

    pub fn class_name(&self) -> &'static str {
        if self.drag.is_some() {
            "DragDetector"
        } else {
            "ClickDetector"
        }
    }

    pub fn cursor_asset(&self) -> Option<u32> {
        self.cursor
            .strip_prefix("rbxassetid://")
            .or_else(|| self.cursor.strip_prefix("image/"))
            .unwrap_or(&self.cursor)
            .parse::<u32>()
            .ok()
            .filter(|&id| id != 0)
    }
}

#[derive(Component, Clone, Copy, Serialize, Deserialize)]
#[require(Transform)]
pub(crate) struct Model;

#[derive(Component, Clone, Copy, Serialize, Deserialize)]
#[require(Transform)]
pub(crate) struct Folder;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DragSettings {
    pub enabled: bool,
    pub locally: bool,
    pub style: DragStyle,
    pub response: ResponseStyle,
    pub axis: Vec3,
    pub min_translation: Vec3,
    pub max_translation: Vec3,
}

impl Default for DragSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            locally: false,
            style: DragStyle::BestForDevice,
            response: ResponseStyle::Physical,
            axis: Vec3::Y,
            min_translation: Vec3::ZERO,
            max_translation: Vec3::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum DragStyle {
    TranslateLine,
    TranslatePlane,
    TranslatePlaneOrLine,
    TranslateLineOrPlane,
    TranslateViewPlane,
    RotateAxis,
    RotateTrackball,
    #[default]
    BestForDevice = 8,
}

impl DragStyle {
    pub const ITEMS: [Self; 8] = [
        Self::TranslateLine,
        Self::TranslatePlane,
        Self::TranslatePlaneOrLine,
        Self::TranslateLineOrPlane,
        Self::TranslateViewPlane,
        Self::RotateAxis,
        Self::RotateTrackball,
        Self::BestForDevice,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum ResponseStyle {
    Geometric,
    #[default]
    Physical,
    Custom,
}

impl ResponseStyle {
    pub const ITEMS: [Self; 3] = [Self::Geometric, Self::Physical, Self::Custom];
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct DragFrame {
    pub translation: Vec3,
    pub rotation: Quat,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PointerRay {
    pub origin: Vec3,
    pub direction: Dir3,
    pub view: Quat,
    pub modifier: bool,
    pub touch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum PointerAction {
    Move,
    Press,
    Release,
    RightPress,
    RightRelease,
    Cancel,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct DetectorInput {
    pub generation: u32,
    pub ray: Option<PointerRay>,
    pub action: PointerAction,
    pub target: Option<Entity>,
}

impl MapEntities for DetectorInput {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        self.target.map_entities(mapper);
    }
}
