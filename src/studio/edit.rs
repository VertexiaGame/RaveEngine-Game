use crate::common::core::vrtx::{VrtxFileState, reader::load_from_bytes};
use crate::studio::{auth::StoredCredentials, publish::StudioGameList, ui::components};
use bevy::prelude::*;
use bevy_egui::egui;
use crossbeam_channel::{Receiver, bounded};
use std::io::Read;
use std::time::Duration;

const MAX_VRTX_BYTES: u64 = 40 * 1024 * 1024;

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
    pub target: EditStudioTarget,
    pub project: VrtxFileState,
    pub title: String,
    pub description: String,
}

#[derive(Resource, Default)]
pub struct EditStudioState {
    pub started_at_launch: bool,
    pub downloading: bool,
    pub done: bool,
    pub auth_retried: bool,
    pub error: Option<String>,
    pub receiver: Option<Receiver<Result<EditStudioDownload, String>>>,
}

#[derive(Resource, Default)]
pub(crate) struct OpenWebsiteWindow {
    pub open: bool,
    games: StudioGameList,
}

impl OpenWebsiteWindow {
    pub fn show(&mut self) {
        self.open = true;
        self.games = StudioGameList::default();
    }

    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        credentials: Option<&StoredCredentials>,
    ) -> Option<EditStudioTarget> {
        if !self.open {
            return None;
        }
        let Some(credentials) =
            credentials.filter(|credentials| !credentials.ukey.trim().is_empty())
        else {
            self.open = false;
            self.games = StudioGameList::default();
            return None;
        };
        let base_url = crate::common::net::api::api_base();
        self.games.poll(&base_url, &credentials.ukey);
        let size =
            (ctx.content_rect().size() - egui::vec2(30.0, 30.0)).max(egui::vec2(140.0, 120.0));
        let mut selected = None;
        let mut cancelled = false;
        egui::Window::new("Open from Website")
            .default_size(egui::vec2(380.0, 300.0).min(size))
            .max_size(size)
            .frame(components::raised_frame(&ctx.global_style()))
            .open(&mut self.open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(size.x.min(380.0));
                egui::ScrollArea::vertical()
                    .max_height((size.y - 44.0).max(72.0))
                    .show(ui, |ui| {
                        selected = self.games.draw(ui, "Pick a game to open", "Open");
                        cancelled = ui.button("Cancel").clicked();
                    });
            });
        if selected.is_some() || cancelled {
            self.open = false;
        }
        selected.map(|game| EditStudioTarget {
            game_id: game.id,
            base_url,
        })
    }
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
    let game_id = std::env::args_os()
        .skip(1)
        .find_map(|arg| {
            arg.to_str()?
                .strip_prefix("--edit-game=")?
                .parse::<i32>()
                .ok()
                .filter(|id| *id > 0)
        })?;
    Some(EditStudioTarget {
        game_id,
        base_url: crate::common::net::api::api_base(),
    })
}

fn fetch_game_metadata(
    client: &reqwest::blocking::Client,
    base: &str,
    ukey: &str,
    game_id: i32,
) -> Result<(String, String), String> {
    let url = format!("{base}/api/v1/studio/games/{game_id}");
    let resp = client
        .get(&url)
        .header("X-User-Key", ukey)
        .send()
        .map_err(|e| format!("metadata request failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("Could not open this place ({status})"));
    }
    let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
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
    client: &reqwest::blocking::Client,
    base: &str,
    ukey: &str,
    game_id: i32,
) -> Result<VrtxFileState, String> {
    let url = format!("{base}/api/v1/studio/games/{game_id}/vrtx");
    let resp = client
        .get(&url)
        .header("X-User-Key", ukey)
        .send()
        .map_err(|e| format!("download request failed: {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("This place has no published VRTX file to open.".into());
    }
    if !status.is_success() {
        return Err(format!("Could not download this place ({status})"));
    }
    let mut body = Vec::new();
    resp.take(MAX_VRTX_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|e| format!("Could not read the place download: {e}"))?;
    if body.len() as u64 > MAX_VRTX_BYTES {
        return Err("The place file exceeds 40 MiB.".into());
    }
    load_from_bytes(&body).map_err(|e| format!("Could not read the VRTX file: {e}"))
}

fn fetch_edit_download(target: EditStudioTarget, ukey: &str) -> Result<EditStudioDownload, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let base = target.api_base();
    let (title, description) = fetch_game_metadata(&client, &base, ukey, target.game_id)?;
    let project = fetch_game_vrtx(&client, &base, ukey, target.game_id)?;
    Ok(EditStudioDownload {
        target,
        project,
        title,
        description,
    })
}

fn is_auth_error(msg: &str) -> bool {
    msg.ends_with("(401 Unauthorized)")
}

pub fn init_edit_studio_target(
    mut commands: Commands,
    mut next_onboarding: ResMut<NextState<crate::studio::tools::OnboardingState>>,
) {
    let Some(target) = parse_edit_target() else {
        return;
    };
    commands.insert_resource(target);
    commands.insert_resource(EditStudioState {
        started_at_launch: true,
        ..Default::default()
    });
    next_onboarding.set(crate::studio::tools::OnboardingState::Inactive);
}

pub fn auto_login_for_edit(
    target: Option<Res<EditStudioTarget>>,
    state: Option<Res<EditStudioState>>,
    store: Res<crate::studio::auth::StudioAuthStore>,
    mut flow: ResMut<crate::studio::auth::StudioAuthFlow>,
) {
    let (Some(target), Some(state)) = (target, state) else {
        return;
    };
    if state.done || store.is_logged_in() {
        return;
    }
    if flow.is_polling {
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
    let Some(creds) = store.credentials.as_ref() else {
        return;
    };
    if creds.ukey.trim().is_empty() {
        return;
    }
    let target = (*target).clone();
    let ukey = creds.ukey.clone();
    let (tx, rx) = bounded(1);
    state.receiver = Some(rx);
    state.downloading = true;
    state.error = None;
    std::thread::spawn(move || {
        let result = fetch_edit_download(target, &ukey);
        let _ = tx.send(result);
    });
}

pub fn poll_edit_download(
    state: Option<ResMut<EditStudioState>>,
    file_dialog_state: Res<crate::studio::ui::resources::FileDialogState>,
    mut auth_store: ResMut<crate::studio::auth::StudioAuthStore>,
) {
    let Some(mut state) = state else {
        return;
    };
    let receiver = match state.receiver.as_ref() {
        Some(rx) => rx.clone(),
        None => return,
    };
    let result = match receiver.try_recv() {
        Ok(result) => result,
        Err(crossbeam_channel::TryRecvError::Empty) => return,
        Err(crossbeam_channel::TryRecvError::Disconnected) => {
            Err("The download ended before Studio received the place.".into())
        }
    };
    state.receiver = None;
    state.downloading = false;
    match result {
        Ok(download) => {
            state.done = true;
            let _ = file_dialog_state.tx.send(
                crate::studio::ui::resources::FileDialogResult::OpenRemote(Box::new(download)),
            );
        }
        Err(e) => {
            bevy::log::warn!("Edit-studio download failed: {e}");
            if is_auth_error(&e) && !state.auth_retried {
                state.auth_retried = true;
                auth_store.credentials = None;
                return;
            }
            state.done = true;
            state.error = Some(e);
        }
    }
}

pub(crate) fn draw_open_place(
    ctx: &egui::Context,
    state: &mut EditStudioState,
    auth_flow: &mut super::auth::StudioAuthFlow,
) -> bool {
    if state.done && state.error.is_none() {
        return false;
    }

    egui::Modal::new(egui::Id::new("open_website_place"))
        .show(ctx, |ui| {
            ui.heading("Open place from VERTEXIA");
            let error = state.error.as_deref().or(auth_flow.error.as_deref());
            if let Some(error) = error {
                ui.label(error);
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if state.downloading {
                        "Downloading the published place…"
                    } else {
                        "Sign in to VERTEXIA in your browser to open this place."
                    });
                });
            }
            let failed = error.is_some();
            ui.horizontal(|ui| {
                if failed && ui.button("Retry").clicked() {
                    state.done = false;
                    state.error = None;
                    state.auth_retried = false;
                    *auth_flow = super::auth::StudioAuthFlow::default();
                }
                ui.button("Cancel").clicked()
            })
            .inner
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, TcpListener};

    #[test]
    fn normalize_edit_base_trims_and_defaults() {
        assert_eq!(
            normalize_edit_base("http://localhost:3000/"),
            "http://localhost:3000"
        );
        assert_eq!(
            normalize_edit_base("  "),
            crate::common::net::api::api_base()
        );
        assert_eq!(normalize_edit_base(""), crate::common::net::api::api_base());
    }

    #[test]
    fn downloads_place_metadata_and_vrtx_with_studio_credentials() {
        let mut vrtx = b"VRTX".to_vec();
        vrtx.extend_from_slice(&0u32.to_le_bytes());
        for value in [0.0f32, -40.0, 0.0] {
            vrtx.extend_from_slice(&value.to_le_bytes());
        }
        vrtx.extend_from_slice(&0u32.to_le_bytes());

        let download = download_place(vrtx).unwrap();
        assert_eq!(download.target.game_id, 17);
        assert_eq!(download.title, "My Place");
        assert_eq!(download.description, "Test map");
        assert_eq!(download.project.gravity, Vec3::new(0.0, -40.0, 0.0));
    }

    #[test]
    fn downloads_legacy_godot_place() {
        let payload = [27u32, 1, 4, 1, u32::from(b'v'), 2, 3].map(u32::to_le_bytes);
        let payload = payload.as_flattened();
        let compressed = zstd::encode_all(payload, 0).unwrap();
        let mut vrtx = b"GCPF".to_vec();
        for value in [2, 4096, payload.len() as u32, compressed.len() as u32] {
            vrtx.extend_from_slice(&value.to_le_bytes());
        }
        vrtx.extend_from_slice(&compressed);
        vrtx.extend_from_slice(b"GCPF");

        assert_eq!(download_place(vrtx).unwrap().project.version, 3);
    }

    fn download_place(vrtx: Vec<u8>) -> Result<EditStudioDownload, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let metadata = br#"{"id":17,"name":"My Place","description":"Test map"}"#;
            for (path, body) in [
                ("/api/v1/studio/games/17", metadata.as_slice()),
                ("/api/v1/studio/games/17/vrtx", vrtx.as_slice()),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut request_line = String::new();
                reader.read_line(&mut request_line).unwrap();
                assert_eq!(request_line.trim(), format!("GET {path} HTTP/1.1"));
                assert!(
                    reader
                        .lines()
                        .map(Result::unwrap)
                        .take_while(|line| !line.is_empty())
                        .any(|line| line.eq_ignore_ascii_case("x-user-key: test-key"))
                );
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        });

        let target = EditStudioTarget {
            game_id: 17,
            base_url,
        };
        let download = fetch_edit_download(target, "test-key");
        server.join().unwrap();
        download
    }
}
