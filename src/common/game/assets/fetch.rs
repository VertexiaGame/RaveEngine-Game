use std::collections::HashMap;
use std::time::{Duration, Instant};

use bevy::prelude::*;

use super::meshes::PreparedMesh;

const ASSET_WORKERS: usize = 4;
const ASSET_QUEUE_CAP: usize = 64;
const ASSET_RESULTS_PER_UPDATE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Image,
    Mesh,
    MeshTexture,
    Sound,
}

pub(crate) enum FetchedAsset {
    Bytes(Vec<u8>),
    Mesh(Box<PreparedMesh>),
}

type AssetResult = (u32, AssetKind, Result<FetchedAsset, String>);

struct AssetWorkers {
    tx: crossbeam_channel::Sender<(u32, AssetKind, Option<String>)>,
    rx: std::sync::Mutex<crossbeam_channel::Receiver<AssetResult>>,
}

impl AssetWorkers {
    fn start() -> Self {
        let (job_tx, job_rx) =
            crossbeam_channel::bounded::<(u32, AssetKind, Option<String>)>(ASSET_QUEUE_CAP);
        let (res_tx, res_rx) = crossbeam_channel::bounded::<AssetResult>(ASSET_QUEUE_CAP);
        for _ in 0..ASSET_WORKERS {
            let job_rx = job_rx.clone();
            let res_tx = res_tx.clone();
            std::thread::spawn(move || {
                while let Ok((asset_id, kind, user_ukey)) = job_rx.recv() {
                    let result = match kind {
                        AssetKind::Mesh => fetch_asset_bytes(asset_id, user_ukey.as_deref())
                            .and_then(|bytes| PreparedMesh::load(&bytes))
                            .map(|mesh| FetchedAsset::Mesh(Box::new(mesh))),
                        AssetKind::MeshTexture => {
                            fetch_texture_bytes(asset_id, user_ukey.as_deref())
                                .map(FetchedAsset::Bytes)
                        }
                        _ => fetch_asset_bytes(asset_id, user_ukey.as_deref())
                            .map(FetchedAsset::Bytes),
                    };
                    let _ = res_tx.send((asset_id, kind, result));
                }
            });
        }
        Self {
            tx: job_tx,
            rx: std::sync::Mutex::new(res_rx),
        }
    }
}

fn with_asset_auth(
    req: reqwest::blocking::RequestBuilder,
    user_ukey: Option<&str>,
) -> Result<reqwest::blocking::RequestBuilder, String> {
    if let Ok(api_key) = crate::common::net::api::gameserver_api_key() {
        if !api_key.is_empty() {
            return Ok(req.header("X-Gameserver-Key", api_key));
        }
    }
    match user_ukey.filter(|ukey| !ukey.is_empty()) {
        Some(ukey) => Ok(req.query(&[("ukey", ukey)])),
        None => Err("GAMESERVER_API_KEY environment variable is not configured and no user ukey is available".to_string()),
    }
}

fn fetch_asset_bytes(asset_id: u32, user_ukey: Option<&str>) -> Result<Vec<u8>, String> {
    let base = crate::common::net::api::api_base();
    let url = format!("{base}/api/v1/assets/{asset_id}/file");
    let client = crate::common::net::api::blocking_client(Duration::from_secs(10))?;
    let resp = with_asset_auth(client.get(&url), user_ukey)?
        .send()
        .map_err(|e| format!("asset request failed: {e}"))?;
    let status = resp.status();
    let bytes = resp
        .bytes()
        .map_err(|e| format!("failed to read asset response: {e}"))?;
    if !status.is_success() {
        return Err(format!("asset server returned error: {status}"));
    }
    Ok(bytes.to_vec())
}

fn fetch_texture_bytes(asset_id: u32, user_ukey: Option<&str>) -> Result<Vec<u8>, String> {
    let base = crate::common::net::api::api_base();
    let url = format!("{base}/api/v1/assets/{asset_id}/texture");
    let client = crate::common::net::api::blocking_client(Duration::from_secs(10))?;
    let resp = with_asset_auth(client.get(&url), user_ukey)?
        .send()
        .map_err(|e| format!("texture request failed: {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("failed to read texture response: {e}"))?;
    if !status.is_success() {
        return Err(format!("texture server returned error: {status}"));
    }
    Ok(bytes.to_vec())
}

#[derive(Resource, Default)]
pub struct AssetFetchPool(
    Option<std::sync::Arc<AssetWorkers>>,
    std::sync::Mutex<HashMap<(u32, AssetKind), (u32, Instant)>>,
);

impl AssetFetchPool {
    pub fn ensure_started(&mut self) {
        if self.0.is_none() {
            self.0 = Some(std::sync::Arc::new(AssetWorkers::start()));
        }
    }

    pub fn submit(&self, asset_id: u32, user_ukey: Option<String>) -> bool {
        self.submit_kind(asset_id, AssetKind::Image, user_ukey)
    }

    pub fn submit_kind(&self, asset_id: u32, kind: AssetKind, user_ukey: Option<String>) -> bool {
        if self
            .1
            .lock()
            .unwrap()
            .get(&(asset_id, kind))
            .is_some_and(|(_, until)| *until > Instant::now())
        {
            return false;
        }
        match &self.0 {
            Some(workers) => workers.tx.try_send((asset_id, kind, user_ukey)).is_ok(),
            None => false,
        }
    }

    pub fn record_failure(&self, asset_id: u32, kind: AssetKind) {
        let mut retries = self.1.lock().unwrap();
        let attempts = retries
            .get(&(asset_id, kind))
            .map_or(1, |(n, _)| n.saturating_add(1));
        let delay = Duration::from_secs((1u64 << attempts.min(6)).min(60));
        retries.insert((asset_id, kind), (attempts, Instant::now() + delay));
    }

    pub fn clear_failure(&self, asset_id: u32, kind: AssetKind) {
        self.1.lock().unwrap().remove(&(asset_id, kind));
    }

    pub(crate) fn drain_results(&self) -> Vec<AssetResult> {
        match &self.0 {
            Some(workers) => {
                let rx = workers.rx.lock().unwrap();
                let results: Vec<_> = rx.try_iter().take(ASSET_RESULTS_PER_UPDATE).collect();
                for (id, kind, result) in &results {
                    if result.is_err() {
                        self.record_failure(*id, *kind);
                    } else if matches!(kind, AssetKind::Sound) {
                        self.clear_failure(*id, *kind);
                    }
                }
                results
            }
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_mesh_load_is_shared_and_released_after_the_last_entity() {
        use crate::common::game::assets::{
            AssetsPlugin, MeshAssetCache, components::Mesh as MeshComponent,
        };

        let (job_tx, jobs) = crossbeam_channel::bounded(2);
        let (result_tx, results) = crossbeam_channel::bounded(2);
        let pool = AssetFetchPool(
            Some(std::sync::Arc::new(AssetWorkers {
                tx: job_tx,
                rx: std::sync::Mutex::new(results),
            })),
            default(),
        );
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .add_plugins(AssetsPlugin)
            .insert_resource(pool);
        let raw = app
            .world_mut()
            .spawn((
                Transform::default(),
                MeshComponent {
                    asset_id: 38,
                    normalize: false,
                },
            ))
            .id();
        let normalized = app
            .world_mut()
            .spawn((
                Transform::default(),
                MeshComponent {
                    asset_id: 38,
                    normalize: true,
                },
            ))
            .id();

        app.update();
        assert_eq!(jobs.try_recv().unwrap().0, 38);
        assert!(jobs.is_empty());
        let mesh = PreparedMesh::load(b"v 0 0 0\nv 2 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert!(
            result_tx
                .try_send((38, AssetKind::Mesh, Ok(FetchedAsset::Mesh(Box::new(mesh)))))
                .is_ok()
        );

        app.update();
        let cache = app.world().resource::<MeshAssetCache>();
        assert_eq!(cache.colliders.len(), 2);
        assert_eq!(cache.dynamic_colliders.len(), 2);
        assert!(cache.meshes.is_empty());
        assert!(cache.materials.is_empty());
        assert_eq!(
            app.world().get::<Transform>(normalized).unwrap().scale,
            Vec3::splat(0.28)
        );
        assert!(app.world().get::<Mesh3d>(normalized).is_none());

        app.world_mut().despawn(raw);
        app.update();
        assert!(jobs.is_empty());
        assert!(
            app.world()
                .resource::<MeshAssetCache>()
                .meta
                .contains_key(&38)
        );
        app.world_mut().despawn(normalized);
        app.update();
        let cache = app.world().resource::<MeshAssetCache>();
        assert!(cache.meta.is_empty());
        assert!(cache.colliders.is_empty());
        assert!(cache.dynamic_colliders.is_empty());
    }

    #[test]
    fn mesh_fetch_uses_the_studio_playtest_identity_on_the_server() {
        use crate::common::game::assets::{
            MeshAssetCache, PendingMeshFetches, components::Mesh, meshes::fetch_missing_meshes,
        };
        use crate::common::net::auth::PlaytestIdentity;

        let (job_tx, jobs) = crossbeam_channel::bounded(1);
        let (_result_tx, results) = crossbeam_channel::bounded(1);
        let pool = AssetFetchPool(
            Some(std::sync::Arc::new(AssetWorkers {
                tx: job_tx,
                rx: std::sync::Mutex::new(results),
            })),
            default(),
        );
        let mut app = App::new();
        app.insert_resource(pool)
            .insert_resource(PlaytestIdentity {
                ukey: "test-playtest-key".into(),
                ..default()
            })
            .init_resource::<MeshAssetCache>()
            .init_resource::<PendingMeshFetches>()
            .add_systems(Update, fetch_missing_meshes);
        app.world_mut().spawn(Mesh {
            asset_id: 38,
            normalize: false,
        });

        app.update();

        let (asset_id, kind, ukey) = jobs.try_recv().unwrap();
        assert_eq!((asset_id, kind), (38, AssetKind::Mesh));
        assert_eq!(ukey.as_deref(), Some("test-playtest-key"));
    }

    #[test]
    fn failures_are_throttled_by_asset_and_kind() {
        let pool = AssetFetchPool::default();
        pool.record_failure(7, AssetKind::Mesh);
        let retries = pool.1.lock().unwrap();
        assert!(retries[&(7, AssetKind::Mesh)].1 > Instant::now());
        assert!(!retries.contains_key(&(7, AssetKind::MeshTexture)));
        drop(retries);
        pool.clear_failure(7, AssetKind::Mesh);
        assert!(pool.1.lock().unwrap().is_empty());
    }
}
