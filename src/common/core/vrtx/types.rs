use bevy::prelude::*;

pub const FORMAT_VERSION: u32 = 23;
pub(super) const BEVEL_SETTINGS_VERSION: u32 = 23;
pub(super) const DETECTORS_VERSION: u32 = 22;
pub(super) const IMAGE_BRICK_INDEX_VERSION: u32 = 21;
pub const TOOL_GRIP_VERSION: u32 = 20;
pub const TOOLS_VERSION: u32 = 19;
pub const EXPLICIT_TEXTURES_VERSION: u32 = 18;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VrtxBrick {
    #[serde(default)]
    pub detectors: Vec<VrtxDetector>,
    pub spawn_location: Option<crate::common::game::bricks::components::SpawnLocation>,
    pub name: String,
    #[serde(with = "transform_serde")]
    pub transform: Transform,
    pub shape: crate::common::game::bricks::components::BrickShape,
    pub color: Color,
    pub physics_enabled: bool,
    pub bounciness: f32,
    pub player_can_collide: bool,
    pub friction: f32,
    pub gravity_scale: f32,
    pub mass: f32,
    pub show_studs: bool,
    #[serde(default)]
    pub disable_bevel: bool,
    pub material: crate::common::game::bricks::components::BrickMaterial,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VrtxScript {
    pub name: String,
    pub script_type: u8,
    pub code: String,
    pub parent_name: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrtxImage {
    pub name: String,
    pub asset_id: u32,
    pub face: Option<String>,
    pub parent_name: Option<String>,
    pub parent_brick_index: Option<u32>,
    pub transform: Transform,
}

impl VrtxImage {
    pub(crate) fn resolve_parent(
        &self,
        bricks: &[Entity],
        named: &std::collections::HashMap<String, Entity>,
    ) -> Option<Entity> {
        match self.parent_brick_index {
            Some(index) => bricks.get(index as usize).copied(),
            None => self.parent_name.as_ref().and_then(|name| named.get(name)).copied(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VrtxMesh {
    #[serde(default)]
    pub detectors: Vec<VrtxDetector>,
    pub name: String,
    pub asset_id: u32,
    pub normalize: bool,
    pub parent_name: Option<String>,
    #[serde(with = "transform_serde")]
    pub transform: Transform,
    pub physics_enabled: bool,
    pub bounciness: f32,
    pub player_can_collide: bool,
    pub friction: f32,
    pub gravity_scale: f32,
    pub mass: f32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VrtxDetector {
    pub name: String,
    pub(crate) settings: crate::common::game::detectors::ClickDetector,
}

impl VrtxDetector {
    pub(crate) fn snapshot<'a>(
        children: Option<&Children>,
        lookup: impl Fn(Entity) -> Option<(&'a Name, &'a crate::common::game::detectors::ClickDetector)>,
    ) -> Vec<Self> {
        children.into_iter().flat_map(Children::iter).filter_map(lookup)
            .map(|(name, settings)| Self { name: name.to_string(), settings: settings.clone() })
            .collect()
    }

    pub(crate) fn spawn_all(detectors: &[Self], commands: &mut Commands, parent: Entity, replicate: bool) {
        for detector in detectors {
            detector.spawn(commands, parent, replicate);
        }
    }

    pub(crate) fn spawn(&self, commands: &mut Commands, parent: Entity, replicate: bool) -> Entity {
        let mut entity = commands.spawn((Name::new(self.name.clone()), self.settings.clone(), ChildOf(parent)));
        if replicate {
            entity.insert(lightyear::prelude::Replicate::default());
        }
        entity.id()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrtxTexture {
    pub name: String,
    pub id_string: String,
    pub parent_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrtxSound {
    pub name: String,
    pub asset_id: u32,
    pub volume: f32,
    pub speed: f32,
    pub looped: bool,
    pub replicate_time: bool,
    pub playing: bool,
    pub spatial: bool,
    pub parent_name: Option<String>,
    pub transform: Transform,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrtxSettings {
    pub ssao: bool,
    pub bloom: bool,
    pub show_studs: bool,
    pub disable_all_bevels: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrtxPlayers {
    pub speed: f32,
    pub jump_power: f32,
    pub gravity: f32,
    pub speed_response: crate::common::game::movement::SpeedResponse,
    pub friction: f32,
    pub bounciness: f32,
}

impl Default for VrtxPlayers {
    fn default() -> Self {
        Self {
            speed: 16.0 * 0.28,
            jump_power: 50.0 * 0.28,
            gravity: 186.9 * 0.28,
            speed_response: crate::common::game::movement::SpeedResponse::Linear,
            friction: 0.0,
            bounciness: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrtxLighting {
    pub time_of_day: f32,
    pub latitude: f32,
    pub sun_angular_radius: f32,
    pub moon_angular_radius: f32,
    pub night_ambient: Color,
    pub star_density: f32,
    pub sun_illuminance: f32,
    pub moon_illuminance: f32,
    pub ambient_brightness: f32,
    pub fog_density: f32,
    pub volumetric_clouds: bool,
    pub cloud_render_scale: f32,
    pub cloud_raymarch_steps: u32,
    pub cloud_shadow_steps: u32,
    pub planet_radius: f32,
    pub cloud_bottom_height: f32,
    pub cloud_top_height: f32,
    pub cloud_coverage: f32,
    pub cloud_density: f32,
    pub cloud_detail_strength: f32,
    pub cloud_base_edge_softness: f32,
    pub cloud_bottom_softness: f32,
    pub cloud_base_scale: f32,
    pub cloud_detail_scale: f32,
    pub cloud_shadow_step_size: f32,
    pub cloud_shadow_step_multiply: f32,
    pub cloud_forward_scattering_g: f32,
    pub cloud_backward_scattering_g: f32,
    pub cloud_scattering_lerp: f32,
    pub cloud_min_transmittance: f32,
    pub cloud_reprojection_strength: f32,
    pub cloud_wind_velocity: Vec3,
}

impl Default for VrtxLighting {
    fn default() -> Self {
        Self {
            time_of_day: 14.5,
            latitude: 45.0,
            sun_angular_radius: 0.035,
            moon_angular_radius: 0.040,
            night_ambient: Color::srgb(0.12, 0.22, 0.48),
            star_density: 0.85,
            sun_illuminance: 7_000.0,
            moon_illuminance: 900.0,
            ambient_brightness: 1.0,
            fog_density: 1.0,
            volumetric_clouds: true,
            cloud_render_scale: 1.0,
            cloud_raymarch_steps: 12,
            cloud_shadow_steps: 6,
            planet_radius: 6_371_000.0,
            cloud_bottom_height: 1250.0,
            cloud_top_height: 2400.0,
            cloud_coverage: 0.48,
            cloud_density: 0.03,
            cloud_detail_strength: 0.27,
            cloud_base_edge_softness: 0.1,
            cloud_bottom_softness: 0.25,
            cloud_base_scale: 1.5,
            cloud_detail_scale: 42.0,
            cloud_shadow_step_size: 10.0,
            cloud_shadow_step_multiply: 1.3,
            cloud_forward_scattering_g: 0.8,
            cloud_backward_scattering_g: -0.2,
            cloud_scattering_lerp: 0.5,
            cloud_min_transmittance: 0.1,
            cloud_reprojection_strength: 0.95,
            cloud_wind_velocity: Vec3::new(-1.1, 0.0, 2.3),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VrtxTool {
    pub name: String,
    #[serde(with = "transform_serde")]
    pub transform: Transform,
    pub settings: crate::common::game::tools::Tool,
    pub starter_pack: bool,
    pub scripts: Vec<VrtxScript>,
    pub bricks: Vec<VrtxBrick>,
    pub meshes: Vec<VrtxMesh>,
}

#[derive(Debug, Clone)]
pub struct VrtxFileState {
    pub version: u32,
    pub gravity: Vec3,
    pub settings: VrtxSettings,
    pub lighting: VrtxLighting,
    pub players: VrtxPlayers,
    pub camera_transform: Transform,
    pub bricks: Vec<VrtxBrick>,
    pub tools: Vec<VrtxTool>,
    pub scripts: Vec<VrtxScript>,
    pub images: Vec<VrtxImage>,
    pub meshes: Vec<VrtxMesh>,
    pub textures: Vec<VrtxTexture>,
    pub sounds: Vec<VrtxSound>,
}

pub(crate) mod transform_serde {
    use bevy::prelude::*;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(transform: &Transform, serializer: S) -> Result<S::Ok, S::Error> {
        (transform.translation, transform.rotation, transform.scale).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Transform, D::Error> {
        let (translation, rotation, scale) = Deserialize::deserialize(deserializer)?;
        Ok(Transform { translation, rotation, scale })
    }
}
