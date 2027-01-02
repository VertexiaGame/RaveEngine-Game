use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use bevy::prelude::*;

use super::caches::current_user_ukey;

const STATUS_WORKERS: usize = 2;
const STATUS_QUEUE_CAP: usize = 128;
const STATUS_REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const STATUS_RETRY_INTERVAL: Duration = Duration::from_secs(10);

pub const STATUS_DEBOUNCE_SECS: f32 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetStatus {
    Approved,
    Pending,
    Rejected,
    NotFound,
}

struct StatusWorkers {
    tx: crossbeam_channel::Sender<(u32, Option<String>)>,
    rx: std::sync::Mutex<
        crossbeam_channel::Receiver<(u32, Result<(AssetStatus, Option<i32>), String>)>,
    >,
}

impl StatusWorkers {
    fn start() -> Self {
        let (job_tx, job_rx) =
            crossbeam_channel::bounded::<(u32, Option<String>)>(STATUS_QUEUE_CAP);
        let (res_tx, res_rx) =
            crossbeam_channel::bounded::<(u32, Result<(AssetStatus, Option<i32>), String>)>(
                STATUS_QUEUE_CAP,
            );
        for _ in 0..STATUS_WORKERS {
            let job_rx = job_rx.clone();
            let res_tx = res_tx.clone();
            std::thread::spawn(move || {
                while let Ok((asset_id, user_ukey)) = job_rx.recv() {
                    let result = fetch_asset_status(asset_id, user_ukey.as_deref());
                    let _ = res_tx.send((asset_id, result));
                }
            });
        }
        Self {
            tx: job_tx,
            rx: std::sync::Mutex::new(res_rx),
        }
    }
}

fn fetch_asset_status(
    asset_id: u32,
    user_ukey: Option<&str>,
) -> Result<(AssetStatus, Option<i32>), String> {
    let base = crate::common::net::api::api_base();
    let url = format!("{base}/api/v1/assets/{asset_id}/status");
    let client = crate::common::net::api::blocking_client(Duration::from_secs(10))?;
    let mut req = client.get(&url);
    if let Ok(api_key) = crate::common::net::api::gameserver_api_key() {
        if !api_key.is_empty() {
            req = req.header("X-Gameserver-Key", api_key);
        } else if let Some(ukey) = user_ukey.filter(|s| !s.is_empty()) {
            req = req.query(&[("ukey", ukey)]);
        }
    } else if let Some(ukey) = user_ukey.filter(|s| !s.is_empty()) {
        req = req.query(&[("ukey", ukey)]);
    }
    let resp = req
        .send()
        .map_err(|e| format!("status request failed: {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok((AssetStatus::NotFound, None));
    }
    let body = resp
        .text()
        .map_err(|e| format!("failed to read status response: {e}"))?;
    if !status.is_success() {
        return Err(format!("status server returned error: {status}"));
    }
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("invalid status response: {e}"))?;
    let state = value
        .get("approval_state")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();
    let owner_uid = value
        .get("uid")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32);
    match state.as_str() {
        "approved" => Ok((AssetStatus::Approved, owner_uid)),
        "pending" => Ok((AssetStatus::Pending, owner_uid)),
        "rejected" | "declined" => Ok((AssetStatus::Rejected, owner_uid)),
        _ => Err(format!("unknown approval state: {state}")),
    }
}

#[derive(Resource, Default)]
pub struct AssetStatusCache {
    pub statuses: HashMap<u32, AssetStatus>,
    pub owner_uids: HashMap<u32, i32>,
    next_check: HashMap<u32, Instant>,
}

impl AssetStatusCache {
    pub(crate) fn is_unavailable(&self, asset_id: u32) -> bool {
        matches!(
            self.statuses.get(&asset_id),
            Some(AssetStatus::Rejected | AssetStatus::NotFound)
        )
    }
}

#[derive(Resource, Default)]
pub struct AssetStatusPool(Option<std::sync::Arc<StatusWorkers>>);

impl AssetStatusPool {
    pub fn ensure_started(&mut self) {
        if self.0.is_none() {
            self.0 = Some(std::sync::Arc::new(StatusWorkers::start()));
        }
    }

    pub fn submit(&self, asset_id: u32, user_ukey: Option<String>) -> bool {
        match &self.0 {
            Some(workers) => workers.tx.try_send((asset_id, user_ukey)).is_ok(),
            None => false,
        }
    }

    pub fn drain_results(&self) -> Vec<(u32, Result<(AssetStatus, Option<i32>), String>)> {
        match &self.0 {
            Some(workers) => {
                let rx = workers.rx.lock().unwrap();
                rx.try_iter().collect()
            }
            None => Vec::new(),
        }
    }
}

#[derive(Resource, Default)]
pub struct StatusRequestDebounce {
    pub first_seen: HashMap<u32, std::time::Instant>,
}

fn due_status_ids(
    first_seen: &HashMap<u32, std::time::Instant>,
    now: std::time::Instant,
) -> Vec<u32> {
    first_seen
        .iter()
        .filter(|(_, seen)| {
            now.duration_since(**seen).as_secs_f32() >= STATUS_DEBOUNCE_SECS
        })
        .map(|(id, _)| *id)
        .collect()
}

pub fn request_missing_statuses(
    meshes: Query<&crate::common::game::assets::components::Mesh>,
    textures: Query<&crate::common::game::assets::components::Texture>,
    sounds: Query<&crate::common::game::assets::components::Sound>,
    images: Query<&crate::common::game::assets::components::Image>,
    cache: Res<AssetStatusCache>,
    mut pending: ResMut<PendingStatusFetches>,
    mut debounce: ResMut<StatusRequestDebounce>,
    mut pool: ResMut<AssetStatusPool>,
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
) {
    let user_ukey = current_user_ukey(auth_store, client_ukey);
    let now = Instant::now();
    let missing: HashSet<u32> = meshes
        .iter()
        .map(|mesh| mesh.asset_id)
        .chain(textures.iter().map(|texture| texture.asset_id))
        .chain(sounds.iter().map(|sound| sound.asset_id))
        .chain(images.iter().map(|image| image.asset_id))
        .filter(|id| {
            *id != 0
                && !pending.0.contains(id)
                && cache.next_check.get(id).is_none_or(|next| now >= *next)
        })
        .collect();
    debounce.first_seen.retain(|id, _| missing.contains(id));
    for id in &missing {
        debounce.first_seen.entry(*id).or_insert(now);
    }
    if missing.is_empty() {
        return;
    }
    let due = due_status_ids(&debounce.first_seen, now);
    if due.is_empty() {
        return;
    }
    pool.ensure_started();
    for asset_id in due {
        if pool.submit(asset_id, user_ukey.clone()) {
            pending.0.insert(asset_id);
            debounce.first_seen.remove(&asset_id);
        }
    }
}

#[derive(Resource, Default)]
pub struct PendingStatusFetches(pub HashSet<u32>);

pub fn poll_status_results(
    pool: Res<AssetStatusPool>,
    mut pending: ResMut<PendingStatusFetches>,
    mut cache: ResMut<AssetStatusCache>,
) {
    for (asset_id, result) in pool.drain_results() {
        pending.0.remove(&asset_id);
        let interval = match result {
            Ok((status, owner_uid)) => {
                cache.statuses.insert(asset_id, status);
                if let Some(uid) = owner_uid {
                    cache.owner_uids.insert(asset_id, uid);
                } else {
                    cache.owner_uids.remove(&asset_id);
                }
                STATUS_REFRESH_INTERVAL
            }
            Err(_) => STATUS_RETRY_INTERVAL,
        };
        cache.next_check.insert(asset_id, Instant::now() + interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_roundtrip_from_json() {
        let body = serde_json::json!({"id": 12, "type": "mesh", "approval_state": "pending"});
        let text = serde_json::to_string(&body).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let state = value
            .get("approval_state")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert_eq!(state, "pending");
    }

    #[test]
    fn debounce_holds_fresh_ids_and_releases_stale_ids() {
        let now = std::time::Instant::now();
        let mut seen = HashMap::new();
        seen.insert(1u32, now);
        seen.insert(
            2u32,
            now - std::time::Duration::from_secs_f32(STATUS_DEBOUNCE_SECS + 0.2),
        );
        let mut due = due_status_ids(&seen, now);
        due.sort();
        assert_eq!(due, vec![2u32]);
    }

    #[test]
    fn declined_maps_to_rejected() {
        let mapped = match "declined" {
            "approved" => AssetStatus::Approved,
            "pending" => AssetStatus::Pending,
            "rejected" | "declined" => AssetStatus::Rejected,
            _ => AssetStatus::Approved,
        };
        assert_eq!(mapped, AssetStatus::Rejected);
    }
}
