pub mod assets;
pub mod indicator;
pub mod layout;
pub mod panels;
pub mod resources;
pub mod visuals;

pub(crate) mod components;
mod frame;
mod params;
mod playtest;
mod publishing;
mod script_editor;
mod viewport;
mod workspace;
pub(crate) mod tool_objects;

pub use crate::common::core::performance::GraphicsSettings;
pub use assets::{StudioUiAssets, StudioUiTextureIds, setup_ui_assets};
pub use frame::studio_ui;
pub use indicator::{
    CameraSpeedIndicator, FovIndicator, update_camera_fov, updatecameraspeedindicator,
};
pub use params::{UiQueries, UiResources, UiStateResources};
pub use resources::{
    ActiveScriptEditor, CopiedEntityBuffer, FileDialogState, HierarchyDraggedEntity,
    SettingsWindow, StudioSettings, VrtxSaveSettings,
};
#[cfg(feature = "bench")]
pub(crate) use script_editor::line_numbers;
pub use viewport::EditorViewport;
