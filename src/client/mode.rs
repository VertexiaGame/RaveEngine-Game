use bevy::prelude::*;
use super::state::PlaytestState;

pub(crate) fn app_mode() -> &'static str {
    static APP_MODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    APP_MODE
        .get_or_init(|| std::env::var("VERTIGO_APP").unwrap_or_default())
        .as_str()
}

pub fn is_playtesting(playtest: Option<Res<PlaytestState>>) -> bool {
    if app_mode() == "client" {
        return true;
    }
    playtest.map_or(false, |p| p.active)
}
