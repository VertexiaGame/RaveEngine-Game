use bevy::prelude::*;
#[derive(Resource, Default)]
pub struct PlayInClientProcesses {
    pub client_process: Option<std::process::Child>,
}
#[derive(Resource, Default)]
pub struct PlaytestBackup {
    pub bricks: Vec<crate::common::game::bricks::data::BrickData>,
    pub scripts: Vec<crate::common::core::vrtx::VrtxScript>,
    pub images: Vec<crate::common::core::vrtx::VrtxImage>,
    pub meshes: Vec<crate::common::core::vrtx::VrtxMesh>,
    pub textures: Vec<crate::common::core::vrtx::VrtxTexture>,
    pub sounds: Vec<crate::common::core::vrtx::VrtxSound>,
    pub gravity: Option<Vec3>,
    pub players_service: Option<crate::studio::tools::PlayersService>,
}
#[derive(Component)]
pub struct InEditorPlaytestClient;
#[derive(Resource, Default)]
pub struct ActiveScriptEditor {
    pub entity: Option<Entity>,
    pub open: bool,
    pub buffer: String,
    pub error: Option<String>,
    pub open_entities: Vec<Entity>,
}
pub fn cleanup_play_processes_on_exit(
    events: MessageReader<AppExit>,
    mut play_processes: ResMut<PlayInClientProcesses>,
) {
    if !events.is_empty() {
        crate::app::server::bootstrap::request_playtest_server_shutdown();
        if let Some(mut child) = play_processes.client_process.take() {
            let _ = child.kill();
        }
    }
}
