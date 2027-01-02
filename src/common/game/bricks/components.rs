use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, Default, Serialize, Deserialize)]
pub enum BrickShape {
    #[default]
    Block,
    Sphere,
    Cylinder,
    Wedge,
    CornerWedge,
}

impl BrickShape {
    pub fn base_size_studs(self) -> Vec3 {
        match self {
            BrickShape::Block => Vec3::new(4.0, 1.0, 2.0),
            BrickShape::Sphere => Vec3::new(2.0, 2.0, 2.0),
            BrickShape::Cylinder => Vec3::new(4.0, 2.0, 2.0),
            BrickShape::Wedge => Vec3::new(4.0, 1.0, 2.0),
            BrickShape::CornerWedge => Vec3::new(4.0, 1.0, 2.0),
        }
    }

    pub fn base_half_extents_world(self) -> Vec3 {
        self.base_size_studs() * 0.28 * 0.5
    }

    pub fn to_u8(self) -> u8 {
        match self {
            BrickShape::Block => 0,
            BrickShape::Sphere => 1,
            BrickShape::Cylinder => 2,
            BrickShape::Wedge => 3,
            BrickShape::CornerWedge => 4,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(BrickShape::Block),
            1 => Some(BrickShape::Sphere),
            2 => Some(BrickShape::Cylinder),
            3 => Some(BrickShape::Wedge),
            4 => Some(BrickShape::CornerWedge),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Block" | "Part" | "Cube" => Some(BrickShape::Block),
            "Sphere" | "Ball" => Some(BrickShape::Sphere),
            "Cylinder" => Some(BrickShape::Cylinder),
            "Wedge" => Some(BrickShape::Wedge),
            "CornerWedge" | "Corner Wedge" | "Cornerwedge" => Some(BrickShape::CornerWedge),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            BrickShape::Block => "Block",
            BrickShape::Sphere => "Sphere",
            BrickShape::Cylinder => "Cylinder",
            BrickShape::Wedge => "Wedge",
            BrickShape::CornerWedge => "CornerWedge",
        }
    }

    pub fn default_name_prefix(self) -> &'static str {
        match self {
            BrickShape::Block => "Part",
            BrickShape::Sphere => "Sphere",
            BrickShape::Cylinder => "Cylinder",
            BrickShape::Wedge => "Wedge",
            BrickShape::CornerWedge => "CornerWedge",
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Reflect, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[reflect(Component)]
pub enum BrickMaterial {
    #[default]
    SmoothPlastic,
    Metal,
    Rock,
    Sand,
    Snow,
    WoodPlanks,
    Grass,
    Brick,
}

impl BrickMaterial {
    pub fn to_u8(self) -> u8 {
        match self {
            BrickMaterial::SmoothPlastic => 0,
            BrickMaterial::Metal => 1,
            BrickMaterial::Rock => 2,
            BrickMaterial::Sand => 3,
            BrickMaterial::Snow => 4,
            BrickMaterial::WoodPlanks => 5,
            BrickMaterial::Grass => 6,
            BrickMaterial::Brick => 7,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(BrickMaterial::SmoothPlastic),
            1 => Some(BrickMaterial::Metal),
            2 => Some(BrickMaterial::Rock),
            3 => Some(BrickMaterial::Sand),
            4 => Some(BrickMaterial::Snow),
            5 => Some(BrickMaterial::WoodPlanks),
            6 => Some(BrickMaterial::Grass),
            7 => Some(BrickMaterial::Brick),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "SmoothPlastic" | "Smooth Plastic" | "Plastic" => Some(BrickMaterial::SmoothPlastic),
            "Metal" => Some(BrickMaterial::Metal),
            "Rock" => Some(BrickMaterial::Rock),
            "Sand" => Some(BrickMaterial::Sand),
            "Snow" => Some(BrickMaterial::Snow),
            "WoodPlanks" | "Wood Planks" | "Wood" => Some(BrickMaterial::WoodPlanks),
            "Grass" => Some(BrickMaterial::Grass),
            "Brick" => Some(BrickMaterial::Brick),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            BrickMaterial::SmoothPlastic => "SmoothPlastic",
            BrickMaterial::Metal => "Metal",
            BrickMaterial::Rock => "Rock",
            BrickMaterial::Sand => "Sand",
            BrickMaterial::Snow => "Snow",
            BrickMaterial::WoodPlanks => "WoodPlanks",
            BrickMaterial::Grass => "Grass",
            BrickMaterial::Brick => "Brick",
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Reflect, Default, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Brick;

#[derive(Component, Clone, Copy, Debug, Reflect, Default, Serialize, Deserialize)]
#[reflect(Component)]
pub struct BrickShapeComponent {
    pub shape: BrickShape,
    #[serde(default)]
    pub disable_bevel: bool,
}

#[derive(Resource, Default)]
pub struct WorkspaceDisableBevels(pub bool);

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Brick, BrickShapeComponent, BrickPhysics)]
pub struct SpawnLocation {
    pub enabled: bool,
}

impl SpawnLocation {
    pub const SIZE_SCALE: Vec3 = Vec3::new(1.5, 1.0, 3.0);
}

impl Default for SpawnLocation {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Component, Clone, Copy, Debug, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct BrickPhysics {
    pub enabled: bool,
    pub bounciness: f32,
    pub player_can_collide: bool,
    pub friction: f32,
    pub gravity_scale: f32,
    pub mass: f32,
}

impl Default for BrickPhysics {
    fn default() -> Self {
        Self {
            enabled: false,
            bounciness: 0.0,
            player_can_collide: true,
            friction: 0.3,
            gravity_scale: 1.0,
            mass: 1.0,
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct BrickColor {
    pub color: Color,
}

impl Default for BrickColor {
    fn default() -> Self {
        Self {
            color: Color::Srgba(Srgba::new(0.84, 0.24, 0.16, 1.0)),
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct BrickStuds {
    pub enabled: bool,
}

impl Default for BrickStuds {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BrickMeshKey {
    pub shape: BrickShape,
    pub scale_key: [u32; 3],
    pub detail: crate::common::core::performance::ViewDistance,
}
