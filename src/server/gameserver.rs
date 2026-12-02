use super::resources::ClientPlayerMap;
use bevy::prelude::*;
use bevy::time::{Timer, TimerMode};
use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT_MAX_PLAYERS: usize = 100;
pub const MIN_MAX_PLAYERS: usize = 2;
pub const MAX_MAX_PLAYERS: usize = 100;
pub const HEARTBEAT_INTERVAL_SECS: f32 = 15.0;
pub const REPORT_QUEUE_CAP: usize = 128;
pub const GAME_VRTX_MAX_BYTES: usize = 40 << 20;

#[derive(Resource, Clone, Debug, Default)]
pub struct ServerIdentity {
    pub game_id: Option<i32>,
    pub server_id: Option<String>,
}

#[derive(Resource, Clone, Debug)]
pub struct ServerCapacity {
    pub max_players: usize,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct ClientUkeyMap(pub HashMap<u64, String>);

#[derive(Resource, Debug)]
pub struct HeartbeatTimer(pub Timer);

#[derive(Resource)]
pub struct GameserverReporter {
    tx: Option<crossbeam_channel::Sender<ReportEvent>>,
    rx_capacity: std::sync::Mutex<crossbeam_channel::Receiver<usize>>,
}

#[derive(Clone, Debug)]
enum ReportEvent {
    Join {
        ukey: String,
        ukeys: Vec<String>,
        player_count: usize,
    },
    Leave {
        ukey: String,
        ukeys: Vec<String>,
        player_count: usize,
    },
    Heartbeat {
        ukeys: Vec<String>,
        player_count: usize,
    },
}

pub fn collect_roster(
    player_ids: impl IntoIterator<Item = u64>,
    ukeys: &HashMap<u64, String>,
) -> Vec<String> {
    let mut out: Vec<String> = player_ids
        .into_iter()
        .filter_map(|id| ukeys.get(&id))
        .filter(|ukey| !is_offline_ukey(ukey))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

#[derive(Deserialize, Debug, Clone, Default)]
struct GameConfigResponse {
    #[serde(default)]
    max_players: usize,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct GameserverApiView {
    #[serde(default)]
    player_count: usize,
    #[serde(default)]
    max_players: usize,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct ReportResponse {
    #[serde(default)]
    player_count: usize,
    #[serde(default)]
    server: GameserverApiView,
}

impl Default for ServerCapacity {
    fn default() -> Self {
        Self {
            max_players: DEFAULT_MAX_PLAYERS,
        }
    }
}

impl Default for HeartbeatTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(
            HEARTBEAT_INTERVAL_SECS,
            TimerMode::Repeating,
        ))
    }
}

impl Default for GameserverReporter {
    fn default() -> Self {
        let (_, rx) = crossbeam_channel::bounded(REPORT_QUEUE_CAP);
        Self {
            tx: None,
            rx_capacity: std::sync::Mutex::new(rx),
        }
    }
}

impl ServerIdentity {
    pub fn from_parts(game_id: Option<i32>, server_id: Option<String>) -> Self {
        let resolved_game = game_id
            .filter(|v| *v > 0)
            .or_else(|| {
                std::env::var("VERTIGO_GAME_ID")
                    .ok()
                    .and_then(|v| v.trim().parse::<i32>().ok())
                    .filter(|v| *v > 0)
            });
        let resolved_server = server_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::var("VERTIGO_SERVER_ID")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            });
        Self {
            game_id: resolved_game,
            server_id: resolved_server,
        }
    }

    pub fn is_managed(&self) -> bool {
        self.game_id.is_some()
            && self
                .server_id
                .as_ref()
                .is_some_and(|s| !s.trim().is_empty())
    }

    pub fn game_id_value(&self) -> Option<i32> {
        self.game_id.filter(|v| *v > 0)
    }

    pub fn server_id_value(&self) -> Option<String> {
        self.server_id
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

pub fn normalize_max_players(raw: usize) -> usize {
    if raw == 0 {
        return DEFAULT_MAX_PLAYERS;
    }
    raw.clamp(MIN_MAX_PLAYERS, MAX_MAX_PLAYERS)
}

pub fn is_offline_ukey(ukey: &str) -> bool {
    ukey == "studio_play_local_key" || ukey.starts_with("offline_")
}

pub fn game_vrtx_url(base: &str, game_id: i32) -> String {
    format!("{base}/api/v1/gameserver/games/{game_id}/vrtx")
}

pub fn validate_game_vrtx_bytes(data: &[u8]) -> Result<(), String> {
    if data.len() > GAME_VRTX_MAX_BYTES {
        return Err("game file is too large".to_string());
    }
    if data.len() < 8 || &data[..4] != b"VRTX" {
        return Err("invalid game file".to_string());
    }
    Ok(())
}

pub fn game_vrtx_cache_path(game_id: i32) -> std::path::PathBuf {
    std::env::temp_dir()
        .join("vertexia_maps")
        .join(format!("game_{game_id}.vrtx"))
}

pub fn fetch_game_vrtx(game_id: i32) -> Result<Vec<u8>, String> {
    let base = crate::common::net::api::api_base();
    let api_key = crate::common::net::api::gameserver_api_key()?;
    let url = game_vrtx_url(&base, game_id);
    let client = crate::common::net::api::blocking_client(std::time::Duration::from_secs(60))?;
    let resp = client
        .get(&url)
        .header("X-Gameserver-Key", api_key)
        .send()
        .map_err(|e| format!("game file request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .bytes()
        .map_err(|e| format!("failed to read game file response: {e}"))?;
    if !status.is_success() {
        let detail: String = String::from_utf8_lossy(&body).chars().take(200).collect();
        return Err(format!(
            "game file server returned error: {status}: {detail}"
        ));
    }
    let bytes = body.to_vec();
    validate_game_vrtx_bytes(&bytes)?;
    Ok(bytes)
}

pub fn resolve_server_map_path(game_id: Option<i32>, configured: &str) -> String {
    let Some(id) = game_id.filter(|v| *v > 0) else {
        return configured.to_string();
    };
    let bytes = match fetch_game_vrtx(id) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("Using configured map for game {id}: {e}");
            return configured.to_string();
        }
    };
    let path = game_vrtx_cache_path(id);
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            eprintln!("Failed to cache pulled map for game {id}, using configured map: {e}");
            return configured.to_string();
        }
    }
    if let Err(e) = std::fs::write(&path, &bytes) {
        eprintln!("Failed to cache pulled map for game {id}, using configured map: {e}");
        return configured.to_string();
    }
    let pulled = path.to_string_lossy().into_owned();
    eprintln!("Pulled published map for game {id} into {pulled}");
    pulled
}

pub fn fetch_game_config(game_id: i32) -> Result<usize, String> {
    let base = crate::common::net::api::api_base();
    let api_key = crate::common::net::api::gameserver_api_key()?;
    let url = format!("{base}/api/v1/gameserver/games/{game_id}");
    let client = crate::common::net::api::shared_auth_client()?;
    let resp = client
        .get(&url)
        .header("X-Gameserver-Key", api_key)
        .send()
        .map_err(|e| format!("game config request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("failed to read game config response: {e}"))?;
    if !status.is_success() {
        return Err(format!("game config server returned error: {status}: {body}"));
    }
    let cfg: GameConfigResponse =
        serde_json::from_str(&body).map_err(|e| format!("invalid game config: {e}"))?;
    Ok(normalize_max_players(cfg.max_players))
}

fn send_report(
    server_id: &str,
    route: &str,
    ukey: Option<&str>,
    ukeys: &[String],
    player_count: usize,
) -> Result<ReportResponse, String> {
    let base = crate::common::net::api::api_base();
    let api_key = crate::common::net::api::gameserver_api_key()?;
    let url = format!("{base}/api/v1/gameserver/servers/{server_id}/{route}");
    let client = crate::common::net::api::shared_auth_client()?;
    let payload = match ukey {
        Some(key) => serde_json::json!({"ukey": key, "ukeys": ukeys, "player_count": player_count}),
        None => serde_json::json!({"ukeys": ukeys, "player_count": player_count}),
    };
    let resp = client
        .post(&url)
        .header("X-Gameserver-Key", api_key)
        .json(&payload)
        .send()
        .map_err(|e| format!("gameserver {route} request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("failed to read gameserver {route} response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "gameserver {route} server returned error: {status}: {body}"
        ));
    }
    serde_json::from_str::<ReportResponse>(&body)
        .map_err(|e| format!("invalid gameserver {route} response: {e}"))
}

fn report_max_from_response(response: &ReportResponse) -> Option<usize> {
    if response.server.max_players > 0 {
        Some(normalize_max_players(response.server.max_players))
    } else if response.player_count > 0 {
        None
    } else {
        None
    }
}

impl GameserverReporter {
    pub fn ensure_started(&mut self, identity: &ServerIdentity) {
        if self.tx.is_some() {
            return;
        }
        if !identity.is_managed() {
            return;
        }
        if crate::common::net::api::gameserver_api_key().is_err() {
            return;
        }
        let server_id = match identity.server_id_value() {
            Some(value) => value,
            None => return,
        };
        let (job_tx, job_rx) = crossbeam_channel::bounded::<ReportEvent>(REPORT_QUEUE_CAP);
        let (cap_tx, cap_rx) = crossbeam_channel::bounded::<usize>(REPORT_QUEUE_CAP);
        self.tx = Some(job_tx);
        self.rx_capacity = std::sync::Mutex::new(cap_rx);
        std::thread::spawn(move || {
            while let Ok(event) = job_rx.recv() {
                let result = match &event {
                    ReportEvent::Join {
                        ukey,
                        ukeys,
                        player_count,
                    } => send_report(&server_id, "join", Some(ukey), ukeys, *player_count),
                    ReportEvent::Leave {
                        ukey,
                        ukeys,
                        player_count,
                    } => send_report(&server_id, "leave", Some(ukey), ukeys, *player_count),
                    ReportEvent::Heartbeat {
                        ukeys,
                        player_count,
                    } => send_report(&server_id, "heartbeat", None, ukeys, *player_count),
                };
                match result {
                    Ok(response) => {
                        if let Some(max) = report_max_from_response(&response) {
                            let _ = cap_tx.try_send(max);
                        }
                    }
                    Err(e) => {
                        bevy::log::warn!("Gameserver report failed: {e}");
                    }
                }
            }
        });
    }

    pub fn report_join(&self, ukey: String, ukeys: Vec<String>, player_count: usize) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(ReportEvent::Join {
                ukey,
                ukeys,
                player_count,
            });
        }
    }

    pub fn report_leave(&self, ukey: String, ukeys: Vec<String>, player_count: usize) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(ReportEvent::Leave {
                ukey,
                ukeys,
                player_count,
            });
        }
    }

    pub fn report_heartbeat(&self, ukeys: Vec<String>, player_count: usize) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(ReportEvent::Heartbeat {
                ukeys,
                player_count,
            });
        }
    }

    pub fn drain_capacity_updates_into(&self, out: &mut Vec<usize>) {
        out.clear();
        if let Ok(rx) = self.rx_capacity.lock() {
            out.extend(rx.try_iter());
        }
    }
}

pub fn ensure_gameserver_reporter(
    identity: Res<ServerIdentity>,
    mut reporter: ResMut<GameserverReporter>,
) {
    let identity_cloned = identity.clone();
    reporter.ensure_started(&identity_cloned);
}

pub fn fetch_server_capacity(
    identity: Res<ServerIdentity>,
    mut capacity: ResMut<ServerCapacity>,
) {
    if !identity.is_managed() {
        return;
    }
    let Some(game_id) = identity.game_id_value() else {
        return;
    };
    match fetch_game_config(game_id) {
        Ok(max) => {
            capacity.max_players = max;
            info!(
                "Fetched game {game_id} capacity: max_players={max}",
            );
        }
        Err(e) => {
            warn!("Failed to fetch game {game_id} capacity, keeping default {}: {e}", capacity.max_players);
        }
    }
}

pub fn tick_gameserver_heartbeat(
    time: Res<Time>,
    mut timer: ResMut<HeartbeatTimer>,
    identity: Res<ServerIdentity>,
    reporter: Res<GameserverReporter>,
    players: Res<ClientPlayerMap>,
    ukeys: Res<ClientUkeyMap>,
) {
    timer.0.tick(time.delta());
    if !timer.0.just_finished() {
        return;
    }
    if !identity.is_managed() {
        return;
    }
    reporter.report_heartbeat(
        collect_roster(players.0.keys().copied(), &ukeys.0),
        players.0.len(),
    );
}

pub fn apply_gameserver_capacity(
    mut capacity: ResMut<ServerCapacity>,
    reporter: Res<GameserverReporter>,
    mut buf: Local<Vec<usize>>,
) {
    reporter.drain_capacity_updates_into(&mut buf);
    for max in buf.drain(..) {
        let normalized = normalize_max_players(max);
        if normalized != capacity.max_players {
            capacity.max_players = normalized;
            info!("Updated server capacity: max_players={normalized}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn identity_resolves_cli_over_missing_env() {
        let identity =
            ServerIdentity::from_parts(Some(41), Some("Ab12Cd34".to_string()));
        assert!(identity.is_managed());
        assert_eq!(identity.game_id_value(), Some(41));
        assert_eq!(identity.server_id_value(), Some("Ab12Cd34".to_string()));
    }

    #[test]
    fn identity_rejects_empty_values() {
        let _guard = ENV_LOCK.lock().unwrap();
        let prev_game = std::env::var("VERTIGO_GAME_ID").ok();
        let prev_server = std::env::var("VERTIGO_SERVER_ID").ok();
        unsafe {
            std::env::remove_var("VERTIGO_GAME_ID");
            std::env::remove_var("VERTIGO_SERVER_ID");
        }
        let identity = ServerIdentity::from_parts(Some(0), Some("   ".to_string()));
        assert!(!identity.is_managed());
        assert_eq!(identity.game_id_value(), None);
        assert_eq!(identity.server_id_value(), None);
        unsafe {
            match prev_game {
                Some(value) => std::env::set_var("VERTIGO_GAME_ID", value),
                None => std::env::remove_var("VERTIGO_GAME_ID"),
            }
            match prev_server {
                Some(value) => std::env::set_var("VERTIGO_SERVER_ID", value),
                None => std::env::remove_var("VERTIGO_SERVER_ID"),
            }
        }
    }

    #[test]
    fn identity_prefers_env_when_args_missing() {
        let _guard = ENV_LOCK.lock().unwrap();
        let prev_game = std::env::var("VERTIGO_GAME_ID").ok();
        let prev_server = std::env::var("VERTIGO_SERVER_ID").ok();
        unsafe {
            std::env::set_var("VERTIGO_GAME_ID", "77");
            std::env::set_var("VERTIGO_SERVER_ID", "Qw12Er34");
        }
        let identity = ServerIdentity::from_parts(None, None);
        assert!(identity.is_managed());
        assert_eq!(identity.game_id_value(), Some(77));
        assert_eq!(identity.server_id_value(), Some("Qw12Er34".to_string()));
        unsafe {
            match prev_game {
                Some(value) => std::env::set_var("VERTIGO_GAME_ID", value),
                None => std::env::remove_var("VERTIGO_GAME_ID"),
            }
            match prev_server {
                Some(value) => std::env::set_var("VERTIGO_SERVER_ID", value),
                None => std::env::remove_var("VERTIGO_SERVER_ID"),
            }
        }
    }

    #[test]
    fn max_players_normalizes_like_website() {
        assert_eq!(normalize_max_players(0), DEFAULT_MAX_PLAYERS);
        assert_eq!(normalize_max_players(1), MIN_MAX_PLAYERS);
        assert_eq!(normalize_max_players(2), 2);
        assert_eq!(normalize_max_players(50), 50);
        assert_eq!(normalize_max_players(100), 100);
        assert_eq!(normalize_max_players(1000), MAX_MAX_PLAYERS);
    }

    #[test]
    fn offline_ukeys_never_report() {
        assert!(is_offline_ukey("studio_play_local_key"));
        assert!(is_offline_ukey("offline_test_user"));
        assert!(!is_offline_ukey("some_random_client_ukey"));
        assert!(!is_offline_ukey(""));
    }

    #[test]
    fn roster_collects_spawned_players_sorted() {
        let ukeys: HashMap<u64, String> = [
            (1u64, "bravo_ukey".to_string()),
            (2u64, "offline_guest".to_string()),
            (3u64, "alpha_ukey".to_string()),
            (4u64, "pending_ukey".to_string()),
            (9u64, "alpha_ukey".to_string()),
        ]
        .into_iter()
        .collect();
        let roster = collect_roster([3u64, 1u64, 9u64, 2u64], &ukeys);
        assert_eq!(roster, vec!["alpha_ukey".to_string(), "bravo_ukey".to_string()]);
    }

    #[test]
    fn roster_ignores_unknown_ids() {
        let ukeys: HashMap<u64, String> =
            [(1u64, "only_ukey".to_string())].into_iter().collect();
        let roster = collect_roster([1u64, 42u64], &ukeys);
        assert_eq!(roster, vec!["only_ukey".to_string()]);
    }

    #[test]
    fn game_vrtx_url_points_at_gameserver_download() {
        assert_eq!(
            game_vrtx_url("http://127.0.0.1:3000", 41),
            "http://127.0.0.1:3000/api/v1/gameserver/games/41/vrtx"
        );
    }

    #[test]
    fn game_vrtx_bytes_validate_magic_and_size() {
        assert!(validate_game_vrtx_bytes(&[b'V', b'R', b'T', b'X', 0, 0, 0, 0]).is_ok());
        assert!(validate_game_vrtx_bytes(&[]).is_err());
        assert!(validate_game_vrtx_bytes(b"VRTX123").is_err());
        assert!(validate_game_vrtx_bytes(b"NOPE1234").is_err());
        assert!(validate_game_vrtx_bytes(&vec![0u8; GAME_VRTX_MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn game_vrtx_cache_path_is_per_game() {
        let a = game_vrtx_cache_path(7);
        let b = game_vrtx_cache_path(8);
        assert_ne!(a, b);
        assert_eq!(a.extension().and_then(|s| s.to_str()), Some("vrtx"));
        assert!(a
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains('7'));
    }

    #[test]
    fn resolve_map_without_game_keeps_configured() {
        assert_eq!(
            resolve_server_map_path(None, "maps/default.vrtx"),
            "maps/default.vrtx"
        );
        assert_eq!(
            resolve_server_map_path(Some(0), "maps/default.vrtx"),
            "maps/default.vrtx"
        );
        assert_eq!(
            resolve_server_map_path(Some(-3), "maps/default.vrtx"),
            "maps/default.vrtx"
        );
    }

    #[test]
    fn resolve_map_without_api_key_falls_back() {
        let _guard = ENV_LOCK.lock().unwrap();
        let prev = std::env::var("GAMESERVER_API_KEY").ok();
        unsafe {
            std::env::remove_var("GAMESERVER_API_KEY");
        }
        let resolved = resolve_server_map_path(Some(41), "maps/default.vrtx");
        unsafe {
            match prev {
                Some(value) => std::env::set_var("GAMESERVER_API_KEY", value),
                None => std::env::remove_var("GAMESERVER_API_KEY"),
            }
        }
        assert_eq!(resolved, "maps/default.vrtx");
    }
}
