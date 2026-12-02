use bevy::prelude::*;

#[derive(Resource)]
pub struct ServerSettings {
    pub map_path: String,
    pub port: u16,
    pub bind_addr: std::net::IpAddr,
    pub netcode_key: [u8; 32],
    pub protocol_id: u64,
    pub allow_unauthenticated: bool,
}

#[derive(Resource, Default)]
pub struct ClientPlayerMap(pub std::collections::HashMap<u64, Entity>);

#[derive(Resource, Default)]
pub struct PendingAuths(pub std::collections::HashMap<u64, Entity>);
