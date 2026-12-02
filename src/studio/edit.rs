use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::time::Duration;

#[derive(Resource, Clone, Debug)]
pub struct EditStudioTarget {
    pub game_id: i32,
    pub base_url: String,
}

impl EditStudioTarget {
    pub fn api_base(&self) -> String {
        normalize_edit_base(&self.base_url)
    }
}

pub struct EditStudioDownload {
    pub vrtx_bytes: Option<Vec<u8>>,
    pub title: String,
    pub description: String,
}

#[derive(Resource, Default)]
pub struct EditStudioState {
    pub started: bool,
    pub downloading: bool,
    pub done: bool,
    pub auth_retried: bool,
    pub error: Option<String>,
    pub receiver: Option<Receiver<Result<EditStudioDownload, String>>>,
}

pub fn normalize_edit_base(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/').to_string();
    if trimmed.is_empty() {
        crate::common::net::api::api_base()
    } else {
        trimmed
    }
}

pub fn parse_edit_target() -> Option<EditStudioTarget> {
    let (game_id, base) = crate::studio::auth::browser::try_extract_edit_target_from_args()?;
    if game_id <= 0 {
        return None;
    }
    Some(EditStudioTarget {
        game_id,
        base_url: normalize_edit_base(&base),
    })
}

pub fn edit_target_save_path(game_id: i32) -> String {
    std::env::temp_dir()
        .join(format!("vertexia_edit_{game_id}.vrtx"))
        .to_string_lossy()
        .to_string()
}

fn write_edit_download(game_id: i32, bytes: &[u8]) -> Result<String, String> {
    let path = std::path::PathBuf::from(edit_target_save_path(game_id));
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create cache dir {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(&path, bytes)
        .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(path.to_string_lossy().to_string())
}

fn fetch_game_metadata(
    base: &str,
    ukey: &str,
    game_id: i32,
) -> Result<(String, String), String> {
    let base = normalize_edit_base(base);
    let client = crate::common::net::api::blocking_client(Duration::from_secs(10))?;
    let url = format!("{base}/api/v1/studio/games/{game_id}");
    let resp = client
        .get(&url)
        .header("X-User-Key", ukey)
        .send()
        .map_err(|e| format!("metadata request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().map_err(|e| format!("read metadata response: {e}"))?;
    if !status.is_success() {
        return Err(format!("metadata failed {status}: {body}"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let description = v
        .get("description")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    Ok((name, description))
}

fn fetch_game_vrtx(
    base: &str,
    ukey: &str,
    game_id: i32,
) -> Result<Option<Vec<u8>>, String> {
    let base = normalize_edit_base(base);
    let client = crate::common::net::api::blocking_client(Duration::from_secs(20))?;
    let url = format!("{base}/api/v1/studio/games/{game_id}/vrtx");
    let resp = client
        .get(&url)
        .header("X-User-Key", ukey)
        .send()
        .map_err(|e| format!("download request failed: {e}"))?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    let body = resp
        .bytes()
        .map_err(|e| format!("read download response: {e}"))?
        .to_vec();
    if !status.is_success() {
        let text = String::from_utf8_lossy(&body).to_string();
        return Err(format!("download failed {status}: {text}"));
    }
    if body.len() < 4 {
        return Err("downloaded file is too small".to_string());
    }
    Ok(Some(body))
}

fn fetch_edit_download(
    base: &str,
    ukey: &str,
    game_id: i32,
) -> Result<EditStudioDownload, String> {
    let (title, description) = fetch_game_metadata(base, ukey, game_id)?;
    let vrtx_bytes = fetch_game_vrtx(base, ukey, game_id)?;
    Ok(EditStudioDownload {
        vrtx_bytes,
        title,
        description,
    })
}

fn is_auth_error(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    lower.contains("401") || lower.contains("unauthorized") || lower.contains("unauthorised")
}

pub fn init_edit_studio_target(
    mut commands: Commands,
    mut next_onboarding: ResMut<NextState<crate::studio::tools::OnboardingState>>,
    mut onboarding_data: ResMut<crate::studio::ui::panels::onboarding::OnboardingData>,
    mut publish_window: ResMut<crate::studio::publish::PublishWindow>,
) {
    let Some(target) = parse_edit_target() else {
        return;
    };
    let game_id = target.game_id;
    let base_url = target.api_base();
    commands.insert_resource(target.clone());
    commands.insert_resource(EditStudioState::default());
    next_onboarding.set(crate::studio::tools::OnboardingState::Inactive);
    onboarding_data.quick_open = false;
    onboarding_data.save_path = edit_target_save_path(game_id);
    if onboarding_data.name.trim().is_empty() || onboarding_data.name == "New Project" {
        onboarding_data.name = format!("Game #{game_id}");
    }
    publish_window.editing_game_id = Some(game_id);
    publish_window.editing_base_url = base_url;
    publish_window.status = Some(format!("Loading game #{game_id}"));
}

pub fn auto_login_for_edit(
    target: Option<Res<EditStudioTarget>>,
    store: Res<crate::studio::auth::StudioAuthStore>,
    mut flow: ResMut<crate::studio::auth::StudioAuthFlow>,
) {
    let Some(target) = target else {
        return;
    };
    if store.is_logged_in() {
        return;
    }
    if flow.receiver.is_some() || flow.state.is_some() || flow.is_polling {
        return;
    }
    if flow.error.is_some() {
        return;
    }
    if let Err(e) =
        crate::studio::auth::start_studio_auth_flow_with_base(&mut flow, &target.api_base())
    {
        flow.error = Some(e);
    }
}

pub fn kick_off_edit_download(
    target: Option<Res<EditStudioTarget>>,
    store: Res<crate::studio::auth::StudioAuthStore>,
    state: Option<ResMut<EditStudioState>>,
) {
    let (Some(target), Some(mut state)) = (target, state) else {
        return;
    };
    if state.downloading || state.done || state.receiver.is_some() {
        return;
    }
    let Some(creds) = store.credentials.clone() else {
        return;
    };
    if creds.ukey.trim().is_empty() {
        return;
    }
    let base = target.api_base();
    let ukey = creds.ukey.clone();
    let game_id = target.game_id;
    let (tx, rx): (
        Sender<Result<EditStudioDownload, String>>,
        Receiver<Result<EditStudioDownload, String>>,
    ) = unbounded();
    state.receiver = Some(rx);
    state.downloading = true;
    state.started = true;
    state.error = None;
    std::thread::spawn(move || {
        let result = fetch_edit_download(&base, &ukey, game_id);
        let _ = tx.send(result);
    });
}

pub fn poll_edit_download(
    target: Option<Res<EditStudioTarget>>,
    state: Option<ResMut<EditStudioState>>,
    mut onboarding_data: ResMut<crate::studio::ui::panels::onboarding::OnboardingData>,
    mut publish_window: ResMut<crate::studio::publish::PublishWindow>,
    file_dialog_state: Res<crate::studio::ui::resources::FileDialogState>,
    mut auth_store: ResMut<crate::studio::auth::StudioAuthStore>,
) {
    let (Some(target), Some(mut state)) = (target, state) else {
        return;
    };
    let receiver = match state.receiver.as_ref() {
        Some(rx) => rx.clone(),
        None => return,
    };
    let Ok(result) = receiver.try_recv() else {
        return;
    };
    state.receiver = None;
    state.downloading = false;
    match result {
        Ok(download) => {
            state.done = true;
            state.error = None;
            let game_id = target.game_id;
            let save_path = edit_target_save_path(game_id);
            if !download.title.trim().is_empty() {
                onboarding_data.name = download.title.clone();
                publish_window.title = download.title.clone();
            } else {
                onboarding_data.name = format!("Game #{game_id}");
                if publish_window.title.trim().is_empty() {
                    publish_window.title = format!("Game #{game_id}");
                }
            }
            onboarding_data.description = download.description.clone();
            publish_window.description = download.description.clone();
            publish_window.editing_game_id = Some(game_id);
            publish_window.editing_base_url = target.api_base();
            onboarding_data.save_path = save_path.clone();
            if let Some(bytes) = download.vrtx_bytes {
                let path_clone = match write_edit_download(game_id, &bytes) {
                    Ok(p) => p,
                    Err(msg) => {
                        state.error = Some(msg.clone());
                        publish_window.status = Some(msg.clone());
                        bevy::log::warn!("Edit-studio download write failed: {msg}");
                        return;
                    }
                };
                let _ = file_dialog_state.tx.send(
                    crate::studio::ui::resources::FileDialogResult::OpenFile(
                        std::path::PathBuf::from(path_clone),
                    ),
                );
                publish_window.status = Some(format!("Loaded game #{game_id}"));
            } else {
                publish_window.status = Some(format!(
                    "No saved file for game #{game_id} yet so starting fresh"
                ));
            }
        }
        Err(e) => {
            bevy::log::warn!("Edit-studio download failed: {e}");
            if is_auth_error(&e) && !state.auth_retried {
                state.auth_retried = true;
                state.downloading = false;
                state.done = false;
                state.error = None;
                crate::studio::auth::clear_studio_credentials();
                auth_store.credentials = None;
                publish_window.status = Some("Your session ran out please log in again".to_string());
                return;
            }
            state.done = true;
            state.error = Some(e.clone());
            publish_window.status = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_edit_base_trims_and_defaults() {
        assert_eq!(
            normalize_edit_base("http://localhost:3000/"),
            "http://localhost:3000"
        );
        assert_eq!(normalize_edit_base("  "), crate::common::net::api::api_base());
        assert_eq!(normalize_edit_base(""), crate::common::net::api::api_base());
    }

    #[test]
    fn edit_target_save_path_contains_game_id() {
        let path = edit_target_save_path(123);
        assert!(path.contains("123"));
        assert!(path.ends_with(".vrtx"));
    }
}
