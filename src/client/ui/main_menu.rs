use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::common::net::api::api_base;
use crate::common::net::avatar::AvatarAppearance;
use crate::common::net::components::Player;
use crate::common::net::messages::{GameChannel, ResetCharacterRequest};
use crate::common::net::player_life::PlayerLife;
use lightyear::prelude::MessageSender;

const ICON_PATHS: [(&str, &str); 7] = [
    ("players", "content/game/ui/stuff/players.png"),
    ("settings", "content/game/ui/stuff/settings.png"),
    ("report", "content/game/ui/stuff/report.png"),
    ("linkto", "content/game/ui/stuff/linkto.png"),
    ("close", "content/game/ui/stuff/close.png"),
    ("skull", "content/game/ui/stuff/skull.png"),
    ("leave", "content/game/ui/stuff/leave.png"),
];

const MENU_WIDTH: f32 = 506.0;
const MENU_HEIGHT: f32 = 450.0;
const ROW_HEIGHT: f32 = 48.0;
const PILL_HEIGHT: f32 = 40.0;
const INSET: f32 = 4.0;
const GAP: f32 = 10.0;
const PAD: f32 = 10.0;
const RADIUS: f32 = 4.0;
const ICON_LEFT: f32 = 6.0;
const TEXT_LEFT: f32 = 48.0;
const NAME_LEFT: f32 = 58.0;
const ICON_SLOT: f32 = 32.0;
const TAB_FONT_SIZE: f32 = 20.0;
const NAME_FONT_SIZE: f32 = 16.0;
const MENU_ANIM_TIME: f32 = 0.1;
const MENU_SLIDE: f32 = 60.0;
const HEADSHOT_MAX_BYTES: usize = 4 << 20;
const HEADSHOT_TIMEOUT: Duration = Duration::from_secs(10);

const PLAYERS_ICON: (f32, f32) = (32.0, 23.0);
const SETTINGS_ICON: (f32, f32) = (32.0, 18.0);
const REPORT_ICON: (f32, f32) = (23.0, 26.0);
const LINKTO_ICON: (f32, f32) = (23.0, 23.0);
const BUTTON_ICON: (f32, f32) = (32.0, 32.0);

const MENU_BG: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 102);
const ROW_BG: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 102);
const PILL_SELECTED: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(224, 224, 224, 153);
const PILL_SELECTED_HOVER: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(244, 244, 244, 180);
const PILL_IDLE: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 102);
const PILL_IDLE_HOVER: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(81, 81, 81, 150);
const AVATAR_TILE: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(224, 224, 224, 153);
const TEXT_DARK: egui::Color32 = egui::Color32::from_rgb(61, 61, 61);
const TEXT_LIGHT: egui::Color32 = egui::Color32::from_rgb(224, 224, 224);

#[derive(Resource, Default)]
pub struct MainMenuState {
    pub visible: bool,
}

#[derive(Default)]
pub struct MainMenuTextures {
    handles: HashMap<&'static str, Handle<Image>>,
    ids: HashMap<&'static str, egui::TextureId>,
    headshots: HashMap<i32, egui::TextureId>,
}

struct MenuPlayer {
    username: String,
    uid: i32,
}

#[derive(Default)]
pub struct MenuRoster {
    players: Vec<MenuPlayer>,
    count: usize,
}

#[derive(Resource)]
pub struct MenuHeadshots {
    handles: HashMap<i32, Handle<Image>>,
    pending: HashSet<i32>,
    failed: HashSet<i32>,
    tx: Sender<(i32, Vec<u8>)>,
    rx: Receiver<(i32, Vec<u8>)>,
}

impl Default for MenuHeadshots {
    fn default() -> Self {
        let (tx, rx) = unbounded();
        Self {
            handles: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
        }
    }
}

pub fn headshot_url(uid: i32) -> String {
    format!("{}/avatar/headshot/{}", api_base(), uid)
}

pub fn profile_url(uid: i32) -> Option<String> {
    (uid > 0).then(|| format!("{}/u/{}", api_base(), uid))
}

fn fetch_headshot(uid: i32) -> Option<Vec<u8>> {
    let client = crate::common::net::api::blocking_client(HEADSHOT_TIMEOUT).ok()?;
    let resp = client.get(&headshot_url(uid)).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().ok()?.to_vec();
    if bytes.is_empty() || bytes.len() >= HEADSHOT_MAX_BYTES {
        return None;
    }
    Some(bytes)
}

pub fn fetch_menu_headshots(
    players: Query<&AvatarAppearance, With<Player>>,
    mut headshots: ResMut<MenuHeadshots>,
) {
    for appearance in &players {
        let uid = appearance.uid;
        if uid <= 0
            || headshots.handles.contains_key(&uid)
            || headshots.pending.contains(&uid)
            || headshots.failed.contains(&uid)
        {
            continue;
        }
        headshots.pending.insert(uid);
        let sender = headshots.tx.clone();
        std::thread::spawn(move || {
            let _ = sender.send((uid, fetch_headshot(uid).unwrap_or_default()));
        });
    }
}

pub fn apply_menu_headshots(
    mut headshots: ResMut<MenuHeadshots>,
    mut images: ResMut<Assets<Image>>,
) {
    let rx = headshots.rx.clone();
    for (uid, bytes) in rx.try_iter() {
        headshots.pending.remove(&uid);
        if bytes.is_empty() {
            headshots.failed.insert(uid);
            continue;
        }
        match crate::client::avatar::image::decode_ui_image(&bytes) {
            Some(image) => {
                headshots.handles.insert(uid, images.add(image));
            }
            None => {
                headshots.failed.insert(uid);
            }
        }
    }
}

fn build_roster(players: impl Iterator<Item = (u64, String, i32)>) -> Vec<MenuPlayer> {
    let mut roster: Vec<MenuPlayer> = players
        .map(|(client_id, username, uid)| MenuPlayer {
            username: if username.is_empty() {
                format!("Player_{}", client_id)
            } else {
                username
            },
            uid,
        })
        .collect();
    roster.sort_by(|a, b| {
        a.username
            .to_lowercase()
            .cmp(&b.username.to_lowercase())
            .then(a.uid.cmp(&b.uid))
    });
    roster
}

fn refresh_roster(roster: &mut MenuRoster, players: &Query<(Ref<Player>, &AvatarAppearance)>) {
    let mut changed = false;
    let mut count = 0;
    for (player, _) in players.iter() {
        count += 1;
        changed |= player.is_changed();
    }
    if !changed && count == roster.count {
        return;
    }
    roster.players = build_roster(players.iter().map(|(player, appearance)| {
        (player.client_id, player.username.clone(), appearance.uid)
    }));
    roster.count = count;
}

struct MenuIcons {
    players: egui::TextureId,
    settings: egui::TextureId,
    report: egui::TextureId,
    linkto: egui::TextureId,
    close: egui::TextureId,
    skull: egui::TextureId,
    leave: egui::TextureId,
}

struct MenuMetrics {
    menu_size: egui::Vec2,
    row_height: f32,
    pill_height: f32,
    inset: f32,
    gap: f32,
    pad: f32,
    radius: f32,
    icon_left: f32,
    text_left: f32,
    name_left: f32,
    icon_slot: f32,
    scale: f32,
    tab_font: egui::FontId,
    name_font: egui::FontId,
}

impl MenuMetrics {
    fn new(scale: f32) -> Self {
        Self {
            menu_size: egui::vec2(
                (MENU_WIDTH * scale).round(),
                (MENU_HEIGHT * scale).round(),
            ),
            row_height: (ROW_HEIGHT * scale).round(),
            pill_height: (PILL_HEIGHT * scale).round(),
            inset: (INSET * scale).round(),
            gap: (GAP * scale).round(),
            pad: (PAD * scale).round(),
            radius: (RADIUS * scale).round(),
            icon_left: (ICON_LEFT * scale).round(),
            text_left: (TEXT_LEFT * scale).round(),
            name_left: (NAME_LEFT * scale).round(),
            icon_slot: (ICON_SLOT * scale).round(),
            scale,
            tab_font: egui::FontId::new(
                (TAB_FONT_SIZE * scale).round(),
                egui::FontFamily::Proportional,
            ),
            name_font: egui::FontId::new(
                (NAME_FONT_SIZE * scale).round(),
                egui::FontFamily::Proportional,
            ),
        }
    }
}

pub fn toggle_main_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<MainMenuState>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        state.visible = !state.visible;
    }
}

pub(crate) fn prepare_icon(handle: &Handle<Image>, images: &mut Assets<Image>) {
    let needs_prepare = images
        .get(handle)
        .is_some_and(|image| !matches!(image.sampler, bevy::image::ImageSampler::Descriptor(_)));
    if !needs_prepare {
        return;
    }
    let Some(mut image) = images.get_mut(handle) else {
        return;
    };
    let format = image.texture_descriptor.format;
    if format == bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb
        || format == bevy::render::render_resource::TextureFormat::Rgba8Unorm
    {
        if let Some(ref mut data) = image.data {
            for chunk in data.chunks_exact_mut(4) {
                let a = chunk[3] as f32 / 255.0;
                chunk[0] = (chunk[0] as f32 * a) as u8;
                chunk[1] = (chunk[1] as f32 * a) as u8;
                chunk[2] = (chunk[2] as f32 * a) as u8;
            }
        }
    }
    image.sampler =
        bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
            address_mode_u: bevy::image::ImageAddressMode::ClampToEdge,
            address_mode_v: bevy::image::ImageAddressMode::ClampToEdge,
            mag_filter: bevy::image::ImageFilterMode::Linear,
            min_filter: bevy::image::ImageFilterMode::Linear,
            mipmap_filter: bevy::image::ImageFilterMode::Linear,
            ..default()
        });
}

pub(crate) fn icon_uv() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

fn draw_pill(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: egui::Rect,
    m: &MenuMetrics,
    label: &str,
    icon: egui::TextureId,
    icon_size: (f32, f32),
    selected: bool,
) -> bool {
    let response = ui.allocate_rect(rect, egui::Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = match (selected, response.hovered()) {
        (true, true) => PILL_SELECTED_HOVER,
        (true, false) => PILL_SELECTED,
        (false, true) => PILL_IDLE_HOVER,
        (false, false) => PILL_IDLE,
    };
    painter.rect_filled(rect, m.radius, fill);
    let size = egui::vec2(icon_size.0 * m.scale, icon_size.1 * m.scale);
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + m.icon_left, rect.center().y - size.y * 0.5),
        size,
    );
    painter.image(icon, icon_rect, icon_uv(), egui::Color32::WHITE);
    painter.text(
        egui::pos2(rect.min.x + m.text_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        m.tab_font.clone(),
        if selected { TEXT_DARK } else { TEXT_LIGHT },
    );
    response.clicked()
}

fn draw_tab_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    m: &MenuMetrics,
    icons: &MenuIcons,
) {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), m.row_height),
        egui::Sense::hover(),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        let width = (row.width() - m.inset * 2.0 - m.gap) * 0.5;
        let players = egui::Rect::from_min_size(
            egui::pos2(row.min.x + m.inset, row.min.y + m.inset),
            egui::vec2(width, m.pill_height),
        );
        let settings = egui::Rect::from_min_size(
            egui::pos2(players.max.x + m.gap, players.min.y),
            egui::vec2(width, m.pill_height),
        );
        draw_pill(
            ui,
            painter,
            players,
            m,
            "Players",
            icons.players,
            PLAYERS_ICON,
            true,
        );
        draw_pill(
            ui,
            painter,
            settings,
            m,
            "Settings",
            icons.settings,
            SETTINGS_ICON,
            false,
        );
        ui.advance_cursor_after_rect(row);
    });
}

fn draw_player_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    m: &MenuMetrics,
    icons: &MenuIcons,
    headshot: Option<egui::TextureId>,
    username: &str,
    uid: i32,
) {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), m.row_height),
        egui::Sense::hover(),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        painter.rect_filled(row, m.radius, ROW_BG);
        let avatar = egui::Rect::from_min_size(row.min, egui::vec2(m.row_height, m.row_height));
        painter.rect_filled(avatar, m.radius, AVATAR_TILE);
        match headshot {
            Some(tex) => {
                painter.image(tex, avatar, icon_uv(), egui::Color32::WHITE);
            }
            None => {
                let avatar_icon = egui::vec2(PLAYERS_ICON.0 * m.scale, PLAYERS_ICON.1 * m.scale);
                painter.image(
                    icons.players,
                    egui::Rect::from_center_size(avatar.center(), avatar_icon),
                    icon_uv(),
                    egui::Color32::WHITE,
                );
            }
        }
        let right = row.max.x - m.gap;
        let flag_rect = egui::Rect::from_center_size(
            egui::pos2(
                right - m.icon_slot - m.gap - m.icon_slot * 0.5,
                row.center().y,
            ),
            egui::vec2(REPORT_ICON.0 * m.scale, REPORT_ICON.1 * m.scale),
        );
        painter.image(icons.report, flag_rect, icon_uv(), egui::Color32::WHITE);
        let linkto_rect = egui::Rect::from_center_size(
            egui::pos2(right - m.icon_slot * 0.5, row.center().y),
            egui::vec2(LINKTO_ICON.0 * m.scale, LINKTO_ICON.1 * m.scale),
        );
        let link = ui.allocate_rect(linkto_rect, egui::Sense::click());
        if link.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        painter.image(icons.linkto, linkto_rect, icon_uv(), egui::Color32::WHITE);
        if link.clicked()
            && let Some(url) = profile_url(uid)
        {
            crate::common::core::browser::open_browser(&url);
        }
        let name_left = row.min.x + m.name_left;
        let name_right = row.max.x - (m.gap + m.icon_slot) * 2.0;
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(name_left, row.min.y),
                egui::pos2(name_right, row.max.y),
            ))
            .text(
                egui::pos2(name_left, row.center().y),
                egui::Align2::LEFT_CENTER,
                username,
                m.name_font.clone(),
                TEXT_LIGHT,
            );
        ui.advance_cursor_after_rect(row);
    });
}

fn draw_action_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    m: &MenuMetrics,
    icons: &MenuIcons,
) -> bool {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), m.row_height),
        egui::Sense::hover(),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        let width = (row.width() - m.inset * 2.0 - m.gap * 2.0) / 3.0;
        let top = row.min.y + m.inset;
        let close = egui::Rect::from_min_size(
            egui::pos2(row.min.x + m.inset, top),
            egui::vec2(width, m.pill_height),
        );
        let reset = egui::Rect::from_min_size(
            egui::pos2(close.max.x + m.gap, top),
            egui::vec2(width, m.pill_height),
        );
        let leave = egui::Rect::from_min_size(
            egui::pos2(reset.max.x + m.gap, top),
            egui::vec2(width, m.pill_height),
        );
        draw_pill(
            ui,
            painter,
            close,
            m,
            "Close",
            icons.close,
            BUTTON_ICON,
            true,
        );
        let reset_requested = draw_pill(
            ui,
            painter,
            reset,
            m,
            "Reset",
            icons.skull,
            BUTTON_ICON,
            false,
        );
        draw_pill(
            ui,
            painter,
            leave,
            m,
            "Leave",
            icons.leave,
            BUTTON_ICON,
            false,
        );
        ui.advance_cursor_after_rect(row);
        reset_requested
    }).inner
}

pub fn draw_main_menu(
    mut contexts: EguiContexts,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut textures: Local<MainMenuTextures>,
    players: Query<(Ref<Player>, &AvatarAppearance)>,
    mut roster: Local<MenuRoster>,
    headshots: Res<MenuHeadshots>,
    mut state: ResMut<MainMenuState>,
    local_life: Query<&PlayerLife, With<crate::client::LocalPlayer>>,
    mut reset_sender: Query<&mut MessageSender<ResetCharacterRequest>>,
) {
    for (key, path) in ICON_PATHS {
        let handle = if let Some(handle) = textures.handles.get(key) {
            handle.clone()
        } else {
            let handle = asset_server.load(path);
            textures.handles.insert(key, handle.clone());
            handle
        };
        prepare_icon(&handle, &mut images);
        if !textures.ids.contains_key(key) {
            let tex =
                contexts.add_image(bevy_egui::EguiTextureHandle::Strong(handle.clone()));
            textures.ids.insert(key, tex);
        }
    }
    for (uid, handle) in &headshots.handles {
        if !textures.headshots.contains_key(uid) {
            let tex = contexts.add_image(bevy_egui::EguiTextureHandle::Strong(handle.clone()));
            textures.headshots.insert(*uid, tex);
        }
    }

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let anim = ctx.animate_bool_with_time(
        egui::Id::new("client_main_menu_visible"),
        state.visible,
        MENU_ANIM_TIME,
    );
    if anim <= 0.01 {
        return;
    }

    refresh_roster(&mut roster, &players);

    let screen_width = ctx.content_rect().width();
    let scale = (screen_width / 1280.0).clamp(0.7, 1.2);
    let m = MenuMetrics::new(scale);
    let icons = MenuIcons {
        players: textures.ids["players"],
        settings: textures.ids["settings"],
        report: textures.ids["report"],
        linkto: textures.ids["linkto"],
        close: textures.ids["close"],
        skull: textures.ids["skull"],
        leave: textures.ids["leave"],
    };

    let slide = -(1.0 - anim) * MENU_SLIDE * scale;
    let headshot_ids = &textures.headshots;
    let players = &roster.players;

    let reset_requested = egui::Area::new(egui::Id::new("client_main_menu_area"))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, slide))
        .fade_in(false)
        .show(ctx, |ui| show_menu(ui, &m, &icons, players, headshot_ids, anim)).inner;
    if state.visible && reset_requested
        && let Some(life) = local_life.iter().next().filter(|life| life.is_alive())
        && let Some(mut sender) = reset_sender.iter_mut().next()
    {
        let _ = sender.send::<GameChannel>(ResetCharacterRequest { generation: life.generation() });
        state.visible = false;
    }
}

fn show_menu(
    ui: &mut egui::Ui,
    m: &MenuMetrics,
    icons: &MenuIcons,
    players: &[MenuPlayer],
    headshots: &HashMap<i32, egui::TextureId>,
    anim: f32,
) -> bool {
    let (menu_rect, _) = ui.allocate_exact_size(m.menu_size, egui::Sense::hover());
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(anim);
    painter.rect_filled(menu_rect, m.radius, MENU_BG);
    let content = egui::Rect::from_min_max(
        menu_rect.min + egui::vec2(m.pad, m.pad),
        menu_rect.max - egui::vec2(m.pad, m.pad),
    );
    let max_players = ((content.height() - m.row_height * 2.0 - m.gap * 2.0)
        / (m.row_height + m.gap))
        .floor()
        .max(0.0) as usize;
    let visible = players.len().min(max_players);
    let filler = (content.height()
        - m.row_height * (visible as f32 + 2.0)
        - m.gap * (visible as f32 + 1.0))
        .max(0.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, m.gap);
        draw_tab_row(ui, &painter, m, icons);
        for player in &players[..visible] {
            draw_player_row(
                ui,
                &painter,
                m,
                icons,
                headshots.get(&player.uid).copied(),
                &player.username,
                player.uid,
            );
        }
        ui.add_space(filler);
        draw_action_row(ui, &painter, m, icons)
    }).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_toggles_menu_visibility() {
        let mut app = App::new();
        app.init_resource::<MainMenuState>();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.add_systems(Update, toggle_main_menu);

        app.update();
        assert!(!app.world().resource::<MainMenuState>().visible);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(app.world().resource::<MainMenuState>().visible);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(KeyCode::Escape);
        app.update();
        assert!(app.world().resource::<MainMenuState>().visible);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(!app.world().resource::<MainMenuState>().visible);
    }

    fn test_icons() -> MenuIcons {
        MenuIcons {
            players: egui::TextureId::Managed(0),
            settings: egui::TextureId::Managed(1),
            report: egui::TextureId::Managed(2),
            linkto: egui::TextureId::Managed(3),
            close: egui::TextureId::Managed(4),
            skull: egui::TextureId::Managed(5),
            leave: egui::TextureId::Managed(6),
        }
    }

    fn test_players() -> Vec<MenuPlayer> {
        vec![
            MenuPlayer {
                username: "devjuice".to_string(),
                uid: 42,
            },
            MenuPlayer {
                username: "onewhosteps".to_string(),
                uid: 7,
            },
        ]
    }

    fn assert_near(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= 1.0,
            "expected {expected}, got {actual}"
        );
    }

    fn rects_by_color(
        output: &egui::FullOutput,
        color: egui::Color32,
        height: f32,
    ) -> Vec<egui::Rect> {
        let mut rects: Vec<egui::Rect> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == color && rect_shape.rect.height() == height =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .collect();
        rects.sort_by(|a, b| {
            a.min
                .y
                .total_cmp(&b.min.y)
                .then(a.min.x.total_cmp(&b.min.x))
        });
        rects
    }

    #[test]
    fn menu_layout_follows_prototype_geometry() {
        let m = MenuMetrics::new(1.0);
        let icons = test_icons();
        let players = test_players();
        let headshots = HashMap::from([(42, egui::TextureId::Managed(7))]);
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let draw = |ctx: &egui::Context| {
            egui::Area::new(egui::Id::new("test_menu"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .fade_in(false)
                .show(ctx, |ui| show_menu(ui, &m, &icons, &players, &headshots, 1.0));
        };
        let _ = ctx.run(input.clone(), draw);
        let output = ctx.run(input, draw);

        let menus = rects_by_color(&output, MENU_BG, m.menu_size.y);
        assert_eq!(menus.len(), 1);
        let menu = menus[0];
        assert_eq!(menu.size(), m.menu_size);
        let inner_width = m.menu_size.x - m.pad * 2.0;

        let rows = rects_by_color(&output, ROW_BG, m.row_height);
        assert_eq!(rows.len(), 2);
        assert_near(rows[0].min.y, menu.min.y + m.pad + m.row_height + m.gap);
        assert_near(rows[0].min.x, menu.min.x + m.pad);
        assert_near(rows[0].width(), inner_width);
        assert_near(rows[0].height(), m.row_height);
        assert_near(rows[1].min.y, rows[0].max.y + m.gap);
        assert_near(rows[1].height(), m.row_height);

        let avatars = rects_by_color(&output, AVATAR_TILE, m.row_height);
        assert_eq!(avatars.len(), 2);
        for (row, avatar) in rows.iter().zip(avatars.iter()) {
            assert_eq!(avatar.min, row.min);
            assert_near(avatar.width(), m.row_height);
        }

        let selected = rects_by_color(&output, PILL_SELECTED, m.pill_height);
        assert_eq!(selected.len(), 2);
        let players = selected[0];
        let close = selected[1];
        let tab_width = (inner_width - m.inset * 2.0 - m.gap) * 0.5;
        assert_near(players.min.x, menu.min.x + m.pad + m.inset);
        assert_near(players.min.y, menu.min.y + m.pad + m.inset);
        assert_near(players.width(), tab_width);
        assert_near(players.height(), m.pill_height);

        let action_width = (inner_width - m.inset * 2.0 - m.gap * 2.0) / 3.0;
        assert_near(close.min.x, menu.min.x + m.pad + m.inset);
        assert_near(close.width(), action_width);
        assert_near(close.height(), m.pill_height);
        assert_near(close.max.y, menu.max.y - m.pad - m.inset);

        let idle = rects_by_color(&output, PILL_IDLE, m.pill_height);
        assert_eq!(idle.len(), 3);
        let settings = idle[0];
        let reset = idle[1];
        let leave = idle[2];
        assert_near(settings.min.x, players.max.x + m.gap);
        assert_near(settings.min.y, players.min.y);
        assert_near(settings.width(), tab_width);
        assert_near(reset.min.x, close.max.x + m.gap);
        assert_near(reset.min.y, close.min.y);
        assert_near(reset.width(), action_width);
        assert_near(leave.min.x, reset.max.x + m.gap);
        assert_near(leave.width(), action_width);
        assert_near(leave.max.x, menu.max.x - m.pad - m.inset);

        let text_count = output
            .shapes
            .iter()
            .filter(|shape| matches!(shape.shape, egui::Shape::Text(_)))
            .count();
        assert_eq!(text_count, 7);
    }

    #[test]
    fn player_life_menu_reset_responds_to_the_reset_button() {
        let metrics = MenuMetrics::new(1.0);
        let icons = test_icons();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..default()
        };
        let requested = std::cell::Cell::new(false);
        let draw = |ctx: &egui::Context| {
            let result = egui::Area::new(egui::Id::new("reset_menu_test"))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .fade_in(false)
                .show(ctx, |ui| show_menu(ui, &metrics, &icons, &[], &HashMap::new(), 1.0));
            requested.set(result.inner);
        };
        let _ = ctx.run(input.clone(), draw);
        let output = ctx.run(input.clone(), draw);
        let buttons = rects_by_color(&output, PILL_IDLE, metrics.pill_height);
        assert_eq!(buttons.len(), 3);
        for (button, expected) in [(buttons[2], false), (buttons[1], true)] {
            let pos = button.center();
            let mut action_input = input.clone();
            action_input.events.push(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                action_input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run(action_input, draw);
            assert_eq!(requested.get(), expected);
        }
    }

    #[test]
    fn profile_url_targets_website_profile_page() {
        let prev = std::env::var("VERTIGO_API_DOMAIN").ok();
        unsafe {
            std::env::remove_var("VERTIGO_API_DOMAIN");
        }
        let url = profile_url(42).expect("valid uid should build a profile url");
        assert!(url.ends_with("/u/42"));
        assert!(profile_url(0).is_none());
        assert!(profile_url(-3).is_none());
        if let Some(value) = prev {
            unsafe {
                std::env::set_var("VERTIGO_API_DOMAIN", value);
            }
        }
    }

    #[test]
    fn headshot_url_uses_avatar_route() {
        let prev = std::env::var("VERTIGO_API_DOMAIN").ok();
        unsafe {
            std::env::remove_var("VERTIGO_API_DOMAIN");
        }
        let url = headshot_url(42);
        assert!(url.ends_with("/avatar/headshot/42"));
        if let Some(value) = prev {
            unsafe {
                std::env::set_var("VERTIGO_API_DOMAIN", value);
            }
        }
    }

    #[test]
    fn roster_falls_back_for_blank_names_and_sorts() {
        let roster = build_roster(
            [
                (2u64, "onewhosteps".to_string(), 7i32),
                (0u64, String::new(), 0i32),
                (1u64, "Devjuice".to_string(), 42i32),
            ]
            .into_iter(),
        );
        let names: Vec<&str> = roster.iter().map(|p| p.username.as_str()).collect();
        assert_eq!(names, ["Devjuice", "onewhosteps", "Player_0"]);
        assert_eq!(roster[0].uid, 42);
        assert_eq!(roster[1].uid, 7);
        assert_eq!(roster[2].uid, 0);
    }

    #[test]
    fn headshots_channel_starts_empty() {
        let headshots = MenuHeadshots::default();
        assert!(headshots.handles.is_empty());
        assert!(headshots.pending.is_empty());
        assert!(headshots.failed.is_empty());
        assert!(headshots.rx.is_empty());
    }
}
