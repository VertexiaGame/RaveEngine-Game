use bevy::prelude::*;
use crate::studio::ui::panels::settings::SettingsTab;
#[derive(Resource, Default)]
pub struct SettingsWindow {
    pub open: bool,
    pub tab: SettingsTab,
}
#[derive(Resource)]
pub struct VrtxSaveSettings {
    pub include_camera_position: bool,
    pub include_graphics_settings: bool,
}
impl Default for VrtxSaveSettings {
    fn default() -> Self {
        Self {
            include_camera_position: true,
            include_graphics_settings: true,
        }
    }
}
#[derive(Resource)]
pub struct StudioSettings {
    pub mouse_sensitivity: f32,
    pub camera_speed: f32,
    pub fov: f32,
}
impl Default for StudioSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.2,
            camera_speed: 5.0,
            fov: 80.0,
        }
    }
}
