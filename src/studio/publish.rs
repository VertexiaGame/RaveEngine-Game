use crate::studio::ui::{components, visuals as theme};
use bevy::prelude::*;
use bevy_egui::egui;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct PublishCreateRequest {
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct StudioGameEntry {
    pub id: i32,
    pub name: String,
    pub description: String,
}

#[derive(Resource)]
pub struct PublishWindow {
    pub open: bool,
    pub title: String,
    pub description: String,
    pub status: Option<String>,
    pub publishing: bool,
    pub published_game_id: Option<i32>,
    pub editing_game_id: Option<i32>,
    pub editing_base_url: String,
    pub show_create_form: bool,
    games: Vec<StudioGameEntry>,
    games_loading: bool,
    games_error: Option<String>,
    games_fetched_for: Option<String>,
    games_receiver: Option<crossbeam_channel::Receiver<Result<Vec<StudioGameEntry>, String>>>,
    receiver: Option<crossbeam_channel::Receiver<Result<i32, String>>>,
}

impl Default for PublishWindow {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            description: String::new(),
            status: None,
            publishing: false,
            published_game_id: None,
            editing_game_id: None,
            editing_base_url: String::new(),
            show_create_form: false,
            games: Vec::new(),
            games_loading: false,
            games_error: None,
            games_fetched_for: None,
            games_receiver: None,
            receiver: None,
        }
    }
}

impl PublishWindow {
    pub fn poll(&mut self) {
        if let Some(rx) = self.receiver.as_ref() {
            if let Ok(result) = rx.try_recv() {
                match result {
                    Ok(id) => {
                        self.published_game_id = Some(id);
                        if self.editing_game_id.is_some() {
                            self.status = Some(format!("Updated game #{id}"));
                        } else {
                            self.editing_game_id = Some(id);
                            self.status = Some(format!("Published as game #{id}"));
                        }
                    }
                    Err(e) => {
                        self.status = Some(e);
                    }
                }
                self.publishing = false;
                self.receiver = None;
            }
        }
    }
    pub fn is_editing(&self) -> bool {
        self.editing_game_id.is_some()
    }
    pub fn editing_base(&self) -> String {
        let trimmed = self
            .editing_base_url
            .trim()
            .trim_end_matches('/')
            .to_string();
        if trimmed.is_empty() {
            crate::common::net::api::api_base()
        } else {
            trimmed
        }
    }
}

pub fn publish_game(
    ukey: &str,
    title: &str,
    description: &str,
    vrtx_bytes: Vec<u8>,
) -> Result<i32, String> {
    publish_game_with_base(
        &crate::common::net::api::api_base(),
        ukey,
        title,
        description,
        vrtx_bytes,
    )
}
pub fn publish_game_with_base(
    base: &str,
    ukey: &str,
    title: &str,
    description: &str,
    vrtx_bytes: Vec<u8>,
) -> Result<i32, String> {
    let trimmed = base.trim().trim_end_matches('/').to_string();
    let base = if trimmed.is_empty() {
        crate::common::net::api::api_base()
    } else {
        trimmed
    };
    let client = crate::common::net::api::blocking_client(Duration::from_secs(20))?;
    let create_url = format!("{base}/api/v1/studio/games");
    let resp = client
        .post(&create_url)
        .header("X-User-Key", ukey)
        .json(&serde_json::json!({ "name": title, "description": description }))
        .send()
        .map_err(|e| format!("create request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("read create response: {e}"))?;
    if !status.is_success() {
        return Err(format!("create failed {status}: {body}"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let id = v
        .get("id")
        .and_then(|x| x.as_i64())
        .ok_or("missing game id")? as i32;
    let upload_url = format!("{base}/api/v1/studio/games/{id}/vrtx");
    let resp = client
        .post(&upload_url)
        .header("X-User-Key", ukey)
        .header("Content-Type", "application/octet-stream")
        .body(vrtx_bytes)
        .send()
        .map_err(|e| format!("upload request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("read upload response: {e}"))?;
    if !status.is_success() {
        return Err(format!("upload failed {status}: {body}"));
    }
    Ok(id)
}

pub fn publish_game_update(ukey: &str, game_id: i32, vrtx_bytes: Vec<u8>) -> Result<i32, String> {
    publish_game_update_with_base(
        &crate::common::net::api::api_base(),
        ukey,
        game_id,
        vrtx_bytes,
    )
}
pub fn publish_game_update_with_base(
    base: &str,
    ukey: &str,
    game_id: i32,
    vrtx_bytes: Vec<u8>,
) -> Result<i32, String> {
    let trimmed = base.trim().trim_end_matches('/').to_string();
    let base = if trimmed.is_empty() {
        crate::common::net::api::api_base()
    } else {
        trimmed
    };
    let client = crate::common::net::api::blocking_client(Duration::from_secs(20))?;
    let upload_url = format!("{base}/api/v1/studio/games/{game_id}/vrtx");
    let resp = client
        .post(&upload_url)
        .header("X-User-Key", ukey)
        .header("Content-Type", "application/octet-stream")
        .body(vrtx_bytes)
        .send()
        .map_err(|e| format!("upload request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("read upload response: {e}"))?;
    if !status.is_success() {
        return Err(format!("upload failed {status}: {body}"));
    }
    Ok(game_id)
}

pub fn start_publish(
    window: &mut PublishWindow,
    ukey: String,
    title: String,
    description: String,
    vrtx_bytes: Vec<u8>,
) {
    let (tx, rx) = crossbeam_channel::unbounded();
    window.receiver = Some(rx);
    window.publishing = true;
    window.status = None;
    window.published_game_id = None;
    let editing_game_id = window.editing_game_id;
    let editing_base = window.editing_base();
    std::thread::spawn(move || {
        let result = if let Some(game_id) = editing_game_id {
            publish_game_update_with_base(&editing_base, &ukey, game_id, vrtx_bytes)
        } else {
            publish_game(&ukey, &title, &description, vrtx_bytes)
        };
        let _ = tx.send(result);
    });
}

fn normalize_publish_base(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/').to_string();
    if trimmed.is_empty() {
        crate::common::net::api::api_base()
    } else {
        trimmed
    }
}

fn fetch_publish_games(base: &str, ukey: &str) -> Result<Vec<StudioGameEntry>, String> {
    let base = normalize_publish_base(base);
    let client = crate::common::net::api::blocking_client(Duration::from_secs(12))?;
    let url = format!("{base}/api/v1/studio/games");
    let resp = client
        .get(&url)
        .header("X-User-Key", ukey)
        .send()
        .map_err(|e| format!("games request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("read games response: {e}"))?;
    if !status.is_success() {
        return Err(format!("games failed {status}: {body}"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let mut games = Vec::new();
    if let Some(list) = v.get("games").and_then(|x| x.as_array()) {
        for item in list {
            let Some(id) = item.get("id").and_then(|x| x.as_i64()) else {
                continue;
            };
            if id <= 0 || id > i32::MAX as i64 {
                continue;
            }
            games.push(StudioGameEntry {
                id: id as i32,
                name: item
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: item
                    .get("description")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
            });
        }
    }
    Ok(games)
}

fn poll_publish_games(window: &mut PublishWindow) {
    if let Some(rx) = window.games_receiver.as_ref() {
        if let Ok(result) = rx.try_recv() {
            window.games_receiver = None;
            window.games_loading = false;
            match result {
                Ok(games) => {
                    window.games = games;
                    window.games_error = None;
                }
                Err(e) => {
                    window.games_error = Some(e);
                }
            }
        }
    }
}

fn ensure_publish_games(window: &mut PublishWindow, base: &str, ukey: &str) {
    if ukey.trim().is_empty() {
        return;
    }
    let fingerprint = format!("{base}\0{ukey}");
    if window.games_fetched_for.as_deref() != Some(fingerprint.as_str()) {
        window.games = Vec::new();
        window.games_error = None;
        window.games_loading = false;
        window.games_receiver = None;
        window.games_fetched_for = Some(fingerprint);
    }
    if !window.games_loading
        && window.games_receiver.is_none()
        && window.games_error.is_none()
        && window.games.is_empty()
    {
        window.games_loading = true;
        let (tx, rx) = crossbeam_channel::unbounded();
        window.games_receiver = Some(rx);
        let base = normalize_publish_base(base);
        let ukey = ukey.to_string();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_publish_games(&base, &ukey));
        });
    }
}

pub fn draw_publish_window(
    ctx: &egui::Context,
    window: &mut PublishWindow,
    base: &str,
    ukey: &str,
) -> Option<PublishCreateRequest> {
    window.poll();
    let mut open = window.open;
    if !open {
        return None;
    }
    let base_norm = normalize_publish_base(base);
    let showing_picker = window.editing_game_id.is_none() && !window.show_create_form;
    if showing_picker {
        ensure_publish_games(window, &base_norm, ukey);
        poll_publish_games(window);
    }
    let games_snapshot = window.games.clone();
    let mut request = None;
    let mut cancelled = false;
    let mut select_game: Option<StudioGameEntry> = None;
    let mut goto_create = false;
    let mut goto_picker = false;
    let size = (ctx.content_rect().size() - egui::vec2(30.0, 30.0)).max(egui::vec2(140.0, 120.0));
    egui::Window::new("Publish to VERTEXIA")
        .default_size(egui::vec2(380.0, 300.0).min(size))
        .max_size(size)
        .frame(components::raised_frame(&ctx.global_style()))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_width(size.x.min(380.0));
            egui::ScrollArea::vertical()
                .max_height((size.y - 44.0).max(72.0))
                .show(ui, |ui| {
                    if window.editing_game_id.is_some() {
                        draw_update_view(
                            ui,
                            window,
                            &mut request,
                            &mut cancelled,
                            &mut goto_picker,
                        );
                    } else if window.show_create_form {
                        draw_create_view(
                            ui,
                            window,
                            &mut request,
                            &mut cancelled,
                            &mut goto_picker,
                        );
                    } else {
                        draw_picker_view(
                            ui,
                            window,
                            &games_snapshot,
                            &mut select_game,
                            &mut goto_create,
                            &mut cancelled,
                        );
                    }
                });
        });
    if let Some(game) = select_game {
        let fallback = format!("Game #{}", game.id);
        window.editing_game_id = Some(game.id);
        window.editing_base_url = base_norm.clone();
        if game.name.trim().is_empty() {
            window.title = fallback.clone();
        } else {
            window.title = game.name.clone();
        }
        window.description = game.description.clone();
        window.status = None;
        window.published_game_id = None;
        window.show_create_form = false;
    }
    if goto_create {
        window.show_create_form = true;
        window.status = None;
    }
    if goto_picker {
        window.editing_game_id = None;
        window.show_create_form = false;
        window.status = None;
    }
    window.open = open && !cancelled;
    request
}

fn draw_status(ui: &mut egui::Ui, window: &PublishWindow) {
    if let Some(status) = window.status.clone() {
        let is_success = window.published_game_id.is_some();
        ui.label(egui::RichText::new(status).size(12.0).color(if is_success {
            theme::SUCCESS
        } else {
            theme::ERROR
        }));
        ui.add_space(4.0);
    }
}

fn draw_update_view(
    ui: &mut egui::Ui,
    window: &mut PublishWindow,
    request: &mut Option<PublishCreateRequest>,
    cancelled: &mut bool,
    goto_picker: &mut bool,
) {
    let game_id = window.editing_game_id.unwrap_or(0);
    ui.label(egui::RichText::new("Update your game").size(18.0).strong());
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!(
            "This will replace what is live for game #{game_id}"
        ))
        .size(12.0),
    );
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Title").size(11.0).strong());
    ui.add_space(4.0);
    ui.add_enabled(
        false,
        egui::TextEdit::singleline(&mut window.title)
            .hint_text("Game title")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Description").size(11.0).strong());
    ui.add_space(4.0);
    ui.add_enabled(
        false,
        egui::TextEdit::multiline(&mut window.description)
            .hint_text("Description")
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    ui.label(egui::RichText::new("Change the name and description on the website").size(11.0));
    ui.add_space(8.0);
    draw_status(ui, window);
    ui.horizontal_wrapped(|ui| {
        if components::action(ui, "Update", !window.publishing, theme::ACCENT).clicked() {
            *request = Some(PublishCreateRequest {
                title: window.title.trim().to_string(),
                description: window.description.trim().to_string(),
            });
        }
        if window.publishing {
            ui.add(egui::Spinner::new().size(16.0));
            ui.label(egui::RichText::new("Updating").size(12.0));
        }
        if ui.button("Cancel").clicked() {
            *cancelled = true;
        }
    });
    ui.add_space(4.0);
    if ui.button("Pick a different game").clicked() {
        *goto_picker = true;
    }
}

fn draw_create_view(
    ui: &mut egui::Ui,
    window: &mut PublishWindow,
    request: &mut Option<PublishCreateRequest>,
    cancelled: &mut bool,
    goto_picker: &mut bool,
) {
    ui.label(
        egui::RichText::new("Publish a new game")
            .size(18.0)
            .strong(),
    );
    ui.add_space(4.0);
    ui.label(egui::RichText::new("Share what you made with everyone").size(12.0));
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Title").size(11.0).strong());
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut window.title)
            .hint_text("Game title")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Description").size(11.0).strong());
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::multiline(&mut window.description)
            .hint_text("Description")
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(8.0);
    draw_status(ui, window);
    ui.horizontal_wrapped(|ui| {
        if components::action(
            ui,
            "Publish",
            !window.publishing && !window.title.trim().is_empty(),
            theme::ACCENT,
        )
        .clicked()
        {
            *request = Some(PublishCreateRequest {
                title: window.title.trim().to_string(),
                description: window.description.trim().to_string(),
            });
        }
        if window.publishing {
            ui.add(egui::Spinner::new().size(16.0));
            ui.label(egui::RichText::new("Publishing").size(12.0));
        }
        if ui.button("Cancel").clicked() {
            *cancelled = true;
        }
    });
    ui.add_space(4.0);
    if ui.button("Back to games").clicked() {
        *goto_picker = true;
    }
}

fn draw_picker_view(
    ui: &mut egui::Ui,
    window: &mut PublishWindow,
    games: &[StudioGameEntry],
    select_game: &mut Option<StudioGameEntry>,
    goto_create: &mut bool,
    cancelled: &mut bool,
) {
    ui.label(egui::RichText::new("Your games").size(18.0).strong());
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Pick a game to update").size(12.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Refresh").clicked() {
                window.games_error = None;
                window.games_loading = false;
                window.games_receiver = None;
                window.games_fetched_for = None;
            }
        });
    });
    ui.add_space(8.0);
    if window.games_loading && games.is_empty() && window.games_error.is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Spinner::new().size(16.0));
            ui.label(egui::RichText::new("Loading your games").size(12.0));
        });
        ui.add_space(8.0);
    }
    if let Some(err) = window.games_error.clone() {
        ui.label(egui::RichText::new(err).size(12.0).color(theme::ERROR));
        ui.add_space(4.0);
        if ui.button("Retry").clicked() {
            window.games_error = None;
            window.games_loading = false;
            window.games_receiver = None;
            window.games_fetched_for = None;
        }
        ui.add_space(4.0);
    }
    if !window.games_loading && games.is_empty() && window.games_error.is_none() {
        ui.label(egui::RichText::new("You have no games yet").size(12.0));
        ui.add_space(8.0);
    }
    if !games.is_empty() {
        egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() * 0.45).min(280.0))
            .show(ui, |ui| {
                for game in games {
                    let mut display = game.name.trim().to_string();
                    if display.is_empty() {
                        display = format!("Game #{}", game.id);
                    } else if display.chars().count() > 32 {
                        display = display.chars().take(32).collect::<String>();
                    }
                    if ui
                        .add_sized(
                            egui::vec2(ui.available_width(), 56.0),
                            egui::Button::new(display),
                        )
                        .on_hover_text(format!("Update game #{}", game.id))
                        .clicked()
                    {
                        *select_game = Some(game.clone());
                    }
                }
            });
        ui.add_space(8.0);
    }
    draw_status(ui, window);
    if ui
        .add_sized(
            egui::vec2(ui.available_width(), 36.0),
            egui::Button::new("Make a new game"),
        )
        .clicked()
    {
        *goto_create = true;
    }
    ui.add_space(4.0);
    if ui.button("Cancel").clicked() {
        *cancelled = true;
    }
}
