use super::auth::AuthWorkerPool;
use super::avatar;
use super::gameserver;
use super::map;
use super::player;
use super::resources::{ClientPlayerMap, PendingAuths, ServerSettings};
use crate::common::game::lighting::LightingConfig;
use crate::common::net::components::{LightingServiceContainer, ReplicatedLighting};
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::time::Duration;

pub const SERVER_POLL_INTERVAL: Duration = Duration::from_millis(8);

pub struct ServerPlugin {
    pub map_path: String,
    pub port: u16,
    pub bind_addr: std::net::IpAddr,
    pub netcode_key: [u8; 32],
    pub protocol_id: u64,
    pub allow_unauthenticated: bool,
    pub playtest_identity: crate::common::net::auth::PlaytestIdentity,
}

impl Plugin for ServerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ServerSettings {
            map_path: self.map_path.clone(),
            port: self.port,
            bind_addr: self.bind_addr,
            netcode_key: self.netcode_key,
            protocol_id: self.protocol_id,
            allow_unauthenticated: self.allow_unauthenticated,
        })
        .insert_resource(self.playtest_identity.clone())
        .insert_resource(Gravity(Vec3::new(0.0, -186.9 * 0.28, 0.0)))
        .insert_resource(ReplicationMetadata::new(Duration::from_secs_f64(
            1.0 / 30.0,
        )))
        .init_resource::<ClientPlayerMap>()
        .init_resource::<LightingConfig>()
        .init_resource::<PendingAuths>()
        .init_resource::<AuthWorkerPool>()
        .init_resource::<gameserver::ServerIdentity>()
        .init_resource::<gameserver::ServerCapacity>()
        .init_resource::<gameserver::ClientUkeyMap>()
        .init_resource::<gameserver::GameserverReporter>()
        .init_resource::<gameserver::HeartbeatTimer>()
        .init_resource::<player::ChatCooldowns>()
        .init_resource::<player::PlayerSoundCooldowns>()
        .add_plugins(server::ServerPlugins {
            tick_duration: Duration::from_secs_f64(1.0 / 60.0),
        })
        .add_plugins(crate::common::net::ProtocolPlugin)
        .add_systems(
            Startup,
            (
                setup_server,
                map::load_map.after(setup_server),
                gameserver::ensure_gameserver_reporter,
                gameserver::fetch_server_capacity,
            ),
        )
        .add_systems(
            Update,
            (
                player::life::handle_reset_character
                    .before(crate::scripting::plugin::player_life::dispatch_health_signals),
                player::handle_player_moves
                    .after(player::life::handle_reset_character)
                    .after(crate::scripting::plugin::trigger_run_service_events),
                player::handle_hello_messages,
                player::spawn::sync_workspace_spawn_locations
                    .after(crate::scripting::plugin::trigger_run_service_events),
                player::handle_auth_results
                    .after(player::handle_hello_messages)
                    .after(crate::scripting::plugin::trigger_run_service_events),
                gameserver::tick_gameserver_heartbeat,
                gameserver::apply_gameserver_capacity,
                player::sync_players_service_properties
                    .after(crate::scripting::plugin::trigger_run_service_events)
                    .before(player::handle_player_moves),
                player::handle_chat_messages,
                player::handle_sound_requests
                    .after(player::life::handle_reset_character)
                    .after(crate::scripting::plugin::trigger_run_service_events),
                player::tools::prepare_backpacks
                    .after(crate::scripting::plugin::player_life::prepare_characters)
                    .before(crate::scripting::plugin::discover_and_run_server_scripts),
                (
                    player::tools::collect_world_tools,
                    player::tools::handle_tool_toggles,
                    player::tools::sync_tool_inventories,
                    player::tools::handle_tool_activation,
                    crate::scripting::remote_event::receive,
                ).chain().after(crate::scripting::plugin::trigger_run_service_events),
                super::detectors::receive_detector_input
                    .after(crate::scripting::plugin::trigger_run_service_events),
                avatar::handle_requests,
                crate::common::game::assets::sounds::advance_sound_positions,
                crate::common::game::assets::sounds::reset_sound_positions_on_change,
            ),
        )
        .add_systems(
            FixedPostUpdate,
            player::apply_player_movement
                .in_set(PhysicsSystems::Prepare)
                .after(avian3d::physics_transform::PhysicsTransformSystems::TransformToPosition),
        )
        .add_systems(
            PostUpdate,
            (player::life::tick_player_life, player::sync_transforms_to_network)
                .chain()
                .before(ReplicationSystems::Send),
        )
        .add_systems(
            PostUpdate,
            sync_server_lighting.before(ReplicationSystems::Send),
        )
        .add_observer(player::handle_new_client)
        .add_observer(player::handle_client_disconnect);
    }
}

fn setup_server(mut commands: Commands, settings: Res<ServerSettings>) {
    info!(
        "Starting setup_server system on {}:{}",
        settings.bind_addr, settings.port
    );
    let bind_addr = std::net::SocketAddr::new(settings.bind_addr, settings.port);

    if settings.netcode_key == [0u8; 32] {
        warn!("netcode_key false");
    }
    if settings.allow_unauthenticated {
        warn!("studio keys allowed -- playtets/stress test so um if this is unintended fuck!");
    }

    let netcode_config = NetcodeConfig {
        protocol_id: settings.protocol_id,
        private_key: settings.netcode_key,
        client_timeout_secs: 15,
        ..Default::default()
    };

    let server_entity = commands
        .spawn((
            Server::default(),
            ServerUdpIo::default(),
            LocalAddr(bind_addr),
            NetcodeServer::new(netcode_config),
            Transport::new(PriorityConfig::default()),
        ))
        .id();

    commands.trigger(Start {
        entity: server_entity,
    });
    info!("Server entity spawned and Start trigger dispatched");

    commands.insert_resource(crate::scripting::vm::server_vm::ServerScriptVM::new());

    commands.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
    crate::common::game::tools::StarterPack::spawn(&mut commands)
        .insert((Replicate::default(), DisableReplicateHierarchy));

    commands.spawn((
        Name::new("Players"),
        crate::common::net::components::PlayersServiceContainer,
        Replicate::default(),
    ));

    commands.spawn((
        Name::new("Lighting"),
        LightingServiceContainer,
        ReplicatedLighting(LightingConfig::default()),
        Replicate::default(),
    ));

    commands.spawn((
        Name::new("AssetService"),
        crate::common::net::components::AssetServiceContainer,
        Replicate::default(),
    ));
}

pub(crate) fn sync_server_lighting(
    config: Res<LightingConfig>,
    mut lighting: Query<&mut ReplicatedLighting, With<LightingServiceContainer>>,
) {
    if config.is_changed() && let Ok(mut snapshot) = lighting.single_mut() {
        snapshot.set_if_neq(ReplicatedLighting(config.clone()));
    }
}
