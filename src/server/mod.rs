pub mod auth;
pub(crate) mod detectors;
pub mod avatar;
pub mod gameserver;
pub mod map;
pub mod player;
pub mod plugin;
pub mod resources;
pub use auth::AuthWorkerPool;
pub use gameserver::{
    ClientUkeyMap, GAME_VRTX_MAX_BYTES, GameserverReporter, HeartbeatTimer, ServerCapacity,
    ServerIdentity, fetch_game_vrtx, game_vrtx_cache_path, game_vrtx_url, resolve_server_map_path,
    validate_game_vrtx_bytes,
};
pub use plugin::{SERVER_POLL_INTERVAL, ServerPlugin};
pub use resources::{ClientPlayerMap, PendingAuths, ServerSettings};
