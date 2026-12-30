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
use crate::client::network::LeaveGame;

use super::visuals::{
    CARD_RADIUS, SECONDARY_TEXT, SURFACE, SURFACE_HOVER, hover_progress, medium_font,
    panel_visibility, ui_scale,
};

mod settings;
use settings::{MenuSettings, SettingsParams};

const ICON_PATHS: [(&str, &str); 6] = [
    ("players", "content/game/ui/stuff/players.png"),
    ("report", "content/game/ui/stuff/report.png"),
    ("linkto", "content/game/ui/stuff/linkto.png"),
    ("close", "content/game/ui/stuff/close.png"),
    ("skull", "content/game/ui/stuff/skull.png"),
    ("leave", "content/game/ui/stuff/leave.png"),
];

const MENU_WIDTH: f32 = 506.0;
const MENU_HEIGHT: f32 = 450.0;
const ROW_HEIGHT: f32 = 48.0;
const TAB_HEIGHT: f32 = 35.0;
const TAB_BORDER: f32 = 2.0;
const PILL_HEIGHT: f32 = 40.0;
const INSET: f32 = 4.0;
const GAP: f32 = 10.0;
const PAD: f32 = 10.0;
const ICON_LEFT: f32 = 6.0;
const TEXT_LEFT: f32 = 48.0;
const NAME_LEFT: f32 = 58.0;
const ICON_SLOT: f32 = 32.0;
const TAB_FONT_SIZE: f32 = 20.0;
const NAME_FONT_SIZE: f32 = 16.0;
const MENU_SLIDE: f32 = 16.0;
const TAB_TRANSITION: f32 = 0.16;
const HEADSHOT_MAX_BYTES: usize = 4 << 20;
const HEADSHOT_TIMEOUT: Duration = Duration::from_secs(10);

const PLAYERS_ICON: (f32, f32) = (32.0, 23.0);
const REPORT_ICON: (f32, f32) = (23.0, 26.0);
const LINKTO_ICON: (f32, f32) = (23.0, 23.0);
const BUTTON_ICON: (f32, f32) = (32.0, 32.0);

const MENU_BG: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 102);
const ROW_BG: egui::Color32 = SURFACE;
const PILL_SELECTED: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(224, 224, 224, 153);
const PILL_SELECTED_HOVER: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(244, 244, 244, 180);
const PILL_IDLE: egui::Color32 = SURFACE;
const PILL_IDLE_HOVER: egui::Color32 = SURFACE_HOVER;
const AVATAR_TILE: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(224, 224, 224, 153);
const TEXT_DARK: egui::Color32 = egui::Color32::from_rgb(61, 61, 61);
const TEXT_LIGHT: egui::Color32 = SECONDARY_TEXT;

#[derive(Resource, Default)]
pub struct MainMenuState {
    pub visible: bool,
    tab: MenuTab,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum MenuTab {
    #[default]
    Players,
    Settings,
    ReportAbuse,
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
            radius: (CARD_RADIUS * scale).round(),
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
    let response = ui.interact(rect, ui.make_persistent_id(label), egui::Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    painter.rect_filled(rect, m.radius, pill_fill(selected, &response));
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

fn pill_fill(selected: bool, response: &egui::Response) -> egui::Color32 {
    let hover = hover_progress(response);
    if selected {
        PILL_SELECTED.lerp_to_gamma(PILL_SELECTED_HOVER, hover)
    } else {
        PILL_IDLE.lerp_to_gamma(PILL_IDLE_HOVER, hover)
    }
}

fn draw_tab_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    m: &MenuMetrics,
    tab: &mut MenuTab,
) {
    let height = (TAB_HEIGHT * m.scale).round();
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let width = (row.width() - 2.0 * m.gap) / 3.0;
    let tabs = [
        (0.0, MenuTab::Players, "Players"),
        (1.0, MenuTab::Settings, "Settings"),
        (2.0, MenuTab::ReportAbuse, "Report Abuse"),
    ];
    let responses = tabs.map(|(index, item, label)| {
        let rect = egui::Rect::from_min_size(
            row.min + egui::vec2(index * (width + m.gap), 0.0),
            egui::vec2(width, height),
        );
        let response = ui
            .interact(rect, ui.make_persistent_id(label), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            *tab = item;
        }
        (item, label, response)
    });

    let active_index = responses.iter().position(|(item, _, _)| item == tab).unwrap_or_default();
    let position = ui.ctx().animate_value_with_time(
        ui.make_persistent_id("tab_highlight"),
        active_index as f32,
        TAB_TRANSITION,
    );
    let highlight = egui::Rect::from_min_size(
        row.min + egui::vec2(position * (width + m.gap), 0.0),
        egui::vec2(width, height),
    );
    let top = egui::Color32::from_rgba_unmultiplied(224, 224, 224, 51);
    let mut gradient = egui::Mesh::default();
    gradient.colored_vertex(highlight.left_top(), top);
    gradient.colored_vertex(highlight.right_top(), top);
    gradient.colored_vertex(highlight.right_bottom(), egui::Color32::TRANSPARENT);
    gradient.colored_vertex(highlight.left_bottom(), egui::Color32::TRANSPARENT);
    gradient.add_triangle(0, 1, 2);
    gradient.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(gradient));
    painter.rect_filled(
        egui::Rect::from_min_size(
            highlight.min,
            egui::vec2(width, (TAB_BORDER * m.scale).round().max(1.0)),
        ),
        0.0,
        TEXT_LIGHT,
    );

    for (item, label, response) in responses {
        let active = *tab == item;
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                active,
                label,
            )
        });
        if !active {
            painter.rect_filled(
                response.rect,
                0.0,
                egui::Color32::from_white_alpha(18).gamma_multiply(hover_progress(&response)),
            );
        }
        painter.text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            m.tab_font.clone(),
            egui::Color32::WHITE,
        );
    }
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
) -> MenuAction {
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
        let close_requested = draw_pill(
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
        let leave_requested = draw_pill(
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
        if close_requested {
            MenuAction::Close
        } else if reset_requested {
            MenuAction::Reset
        } else if leave_requested {
            MenuAction::Leave
        } else {
            MenuAction::None
        }
    }).inner
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction {
    None,
    Close,
    Reset,
    Leave,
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
    mut settings_params: SettingsParams,
    mut leave_requests: MessageWriter<LeaveGame>,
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

    let anim = panel_visibility(ctx, egui::Id::new("client_main_menu_visible"), state.visible);
    if anim <= 0.01 {
        return;
    }

    refresh_roster(&mut roster, &players);

    let scale = ui_scale(ctx.content_rect().size());
    let mut m = MenuMetrics::new(scale);
    m.name_font = medium_font(ctx, m.name_font.size);
    let icons = MenuIcons {
        players: textures.ids["players"],
        report: textures.ids["report"],
        linkto: textures.ids["linkto"],
        close: textures.ids["close"],
        skull: textures.ids["skull"],
        leave: textures.ids["leave"],
    };

    let slide = -(1.0 - anim) * MENU_SLIDE * scale;
    let headshot_ids = &textures.headshots;
    let players = &roster.players;

    let mut settings = settings_params.snapshot();
    let action = egui::Area::new(egui::Id::new("client_main_menu_area"))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, slide))
        .fade_in(false)
        .interactable(state.visible)
        .show(ctx, |ui| {
            show_menu(ui, &m, &icons, players, headshot_ids, anim, &mut state.tab, &mut settings)
        })
        .inner;
    if !state.visible {
        return;
    }
    settings_params.apply(settings);
    if action == MenuAction::Close {
        state.visible = false;
    }
    if action == MenuAction::Leave {
        state.visible = false;
        leave_requests.write(LeaveGame);
    }
    if action == MenuAction::Reset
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
    tab: &mut MenuTab,
    settings: &mut MenuSettings,
) -> MenuAction {
    let (menu_rect, _) = ui.allocate_exact_size(m.menu_size, egui::Sense::hover());
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(anim);
    painter.rect_filled(menu_rect, m.radius, MENU_BG);
    let content = egui::Rect::from_min_max(
        menu_rect.min + egui::vec2(m.pad, 0.0),
        menu_rect.max - egui::vec2(m.pad, m.pad),
    );
    let tab_height = (TAB_HEIGHT * m.scale).round();
    let body_height = (content.height() - tab_height - m.row_height - 2.0 * m.gap).max(0.0);
    let max_players = ((body_height + m.gap) / (m.row_height + m.gap))
        .floor()
        .max(0.0) as usize;
    let visible = players.len().min(max_players);
    let filler = body_height + m.gap - visible as f32 * (m.row_height + m.gap);
    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, m.gap);
        draw_tab_row(ui, &painter, m, tab);
        match tab {
            MenuTab::Players => {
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
            }
            MenuTab::Settings => {
                settings.draw(ui, m, body_height, anim);
            }
            MenuTab::ReportAbuse => {
                let (body, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), body_height),
                    egui::Sense::hover(),
                );
                painter.text(
                    body.center(),
                    egui::Align2::CENTER_CENTER,
                    "In-game reporting is unavailable.",
                    m.name_font.clone(),
                    TEXT_LIGHT,
                );
            }
        }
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

    fn text_position(output: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.rect.center().to_vec2())
            }
            _ => None,
        })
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
                .show(ctx, |ui| {
                    show_menu(ui, &m, &icons, &players, &headshots, 1.0,
                        &mut MenuTab::Players, &mut MenuSettings::default())
                });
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
        assert_near(rows[0].min.y, menu.min.y + TAB_HEIGHT + m.gap);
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

        let borders = rects_by_color(&output, TEXT_LIGHT, TAB_BORDER);
        assert_eq!(borders.len(), 1);
        let active = borders[0];
        let tab_width = (inner_width - m.gap * 2.0) / 3.0;
        assert_near(active.min.x, menu.min.x + m.pad);
        assert_near(active.min.y, menu.min.y);
        assert_near(active.width(), tab_width);
        for (index, label) in ["Players", "Settings", "Report Abuse"].into_iter().enumerate() {
            let pos = text_position(&output, label).unwrap();
            assert_near(pos.x, active.center().x + index as f32 * (tab_width + m.gap));
            assert_near(pos.y, menu.min.y + TAB_HEIGHT * 0.5);
        }

        let selected = rects_by_color(&output, PILL_SELECTED, m.pill_height);
        assert_eq!(selected.len(), 1);
        let close = selected[0];
        let action_width = (inner_width - m.inset * 2.0 - m.gap * 2.0) / 3.0;
        assert_near(close.min.x, menu.min.x + m.pad + m.inset);
        assert_near(close.width(), action_width);
        assert_near(close.height(), m.pill_height);
        assert_near(close.max.y, menu.max.y - m.pad - m.inset);

        let idle = rects_by_color(&output, PILL_IDLE, m.pill_height);
        assert_eq!(idle.len(), 2);
        let reset = idle[0];
        let leave = idle[1];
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
        assert_eq!(text_count, 8);
    }

    #[test]
    fn settings_dropdown_selects_fullscreen_and_keeps_close_in_place() {
        let metrics = MenuMetrics::new(1.0);
        let icons = test_icons();
        let players = test_players();
        let headshots = HashMap::new();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let mut tab = MenuTab::Players;
        let mut settings = MenuSettings::default();
        settings.fullscreen = Some(false);
        let mut draw = |ctx: &egui::Context| {
            egui::Area::new(egui::Id::new("settings_tab_test"))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .fade_in(false)
                .show(ctx, |ui| {
                    show_menu(ui, &metrics, &icons, &players, &headshots, 1.0, &mut tab, &mut settings)
                });
        };
        let _ = ctx.run(input.clone(), &mut draw);
        let players_output = ctx.run(input.clone(), &mut draw);
        let selected = rects_by_color(&players_output, PILL_SELECTED, metrics.pill_height);
        let close = selected[0];
        let pos = text_position(&players_output, "Settings").unwrap();
        let click_at = |pos| {
            let mut input = input.clone();
            input.events.push(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            input
        };
        let report_pos = text_position(&players_output, "Report Abuse").unwrap();
        let mut report_click = click_at(report_pos);
        report_click.time = Some(0.10);
        let report_output = ctx.run(report_click, &mut draw);
        assert!(text_position(&report_output, "In-game reporting is unavailable.").is_some());

        let mut mid_animation = input.clone();
        mid_animation.time = Some(0.16);
        let middle_output = ctx.run(mid_animation, &mut draw);
        let middle_x = rects_by_color(&middle_output, TEXT_LIGHT, TAB_BORDER)[0].center().x;
        let players_x = text_position(&players_output, "Players").unwrap().x;
        assert!(middle_x > players_x && middle_x < report_pos.x);

        let mut settled = input.clone();
        settled.time = Some(0.40);
        let settled_output = ctx.run(settled, &mut draw);
        let active = rects_by_color(&settled_output, TEXT_LIGHT, TAB_BORDER)[0];
        assert_near(active.center().x, report_pos.x);

        let mut settings_click = click_at(pos);
        settings_click.time = Some(0.50);
        let _ = ctx.run(settings_click, &mut draw);
        let mut settings_input = input.clone();
        settings_input.time = Some(0.75);
        settings_input.events.push(egui::Event::PointerMoved(egui::Pos2::ZERO));
        let settings_output = ctx.run(settings_input, &mut draw);
        let active = rects_by_color(&settings_output, TEXT_LIGHT, TAB_BORDER)[0];
        assert_near(active.center().x, pos.x);
        let settings_close = rects_by_color(&settings_output, PILL_SELECTED, metrics.pill_height)[0];
        assert_near(settings_close.min.y, close.min.y);
        assert!(text_position(&settings_output, "Window mode").is_some());

        let trigger = text_position(&settings_output, "Windowed").unwrap();
        let _ = ctx.run(click_at(trigger), &mut draw);
        let popup_output = ctx.run(input.clone(), &mut draw);
        let fullscreen = text_position(&popup_output, "Fullscreen").unwrap();
        let _ = ctx.run(click_at(fullscreen), &mut draw);

        let resized = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            ..input
        };
        let fullscreen_output = ctx.run(resized, &mut draw);
        assert!(text_position(&fullscreen_output, "Windowed").is_none());
        assert!(text_position(&fullscreen_output, "Fullscreen").is_some());
        assert_eq!(settings.fullscreen, Some(true));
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
        let requested = std::cell::Cell::new(MenuAction::None);
        let draw = |ctx: &egui::Context| {
            let result = egui::Area::new(egui::Id::new("reset_menu_test"))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .fade_in(false)
                .show(ctx, |ui| {
                    show_menu(ui, &metrics, &icons, &[], &HashMap::new(), 1.0,
                        &mut MenuTab::Players, &mut MenuSettings::default())
                });
            requested.set(result.inner);
        };
        let _ = ctx.run(input.clone(), draw);
        let output = ctx.run(input.clone(), draw);
        for (label, expected) in [("Leave", MenuAction::Leave), ("Reset", MenuAction::Reset)] {
            let pos = text_position(&output, label).unwrap();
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
