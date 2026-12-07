use RaveEngineLib::common::net::components::{NetworkTransform, Player};
use RaveEngineLib::common::net::messages::{
    GameChannel, HelloMessage, InputChannel, PlayerMoveMessage, ResetCharacterRequest,
};
use RaveEngineLib::common::net::player_life::{PLAYER_SPAWN_POSITION, PlayerLife};
use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use lightyear::prelude::client::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;


const PING_THRESHOLD_MS: f32 = 100.0;
const MAX_CLIENTS: usize = 100;
const WAVE_SIZE: usize = 5;
const WAVE_INTERVAL: usize = 60;
const MAX_STEPS: usize = 20_000;

#[derive(Resource, Default)]
struct PingSnapshot {
    worst_rtt_ms: f32,
    connected_clients: usize,
    samples_ready: bool,
}

fn sample_pings(
    clients: Query<&PingManager, With<ClientOf>>,
    mut snapshot: ResMut<PingSnapshot>,
    mut counter: Local<u32>,
) {
    *counter += 1;
    if *counter % 30 != 0 {
        return;
    }
    snapshot.connected_clients = clients.iter().len();
    let mut worst = 0.0f32;
    let mut ready = false;
    for ping in &clients {
        if ping.latency_samples_recv() > 0 {
            ready = true;
        }
        worst = worst.max(ping.rtt().as_secs_f32() * 1000.0);
    }
    snapshot.worst_rtt_ms = worst;
    snapshot.samples_ready = ready;
}

fn free_port() -> u16 {
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").expect("failed to bind probe socket");
    let port = socket.local_addr().unwrap().port();
    drop(socket);
    port
}

fn build_server_app(port: u16) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_millis(16))));
    app.add_plugins(RaveEngineLib::common::core::assets::asset_plugin());
    app.init_asset::<bevy::render::mesh::Mesh>();
    app.add_plugins(StatesPlugin);
    app.add_plugins(TransformPlugin);
    app.add_plugins(RaveEngineLib::common::CommonPlugin);
    app.add_plugins(RaveEngineLib::server::ServerPlugin {
        map_path: "assets/maps/does_not_exist.vrtx".to_string(),
        port,
        bind_addr: std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
        netcode_key: [0u8; 32],
        protocol_id: 0,
        allow_unauthenticated: true,
        playtest_identity: RaveEngineLib::common::net::auth::PlaytestIdentity::default(),
    });
    app.init_resource::<PingSnapshot>();
    app.add_systems(Update, sample_pings);
    app.finish();
    app
}

#[derive(Component)]
struct StressHelloSent;

fn trigger_connect(
    mut commands: Commands,
    mut frames: Local<u32>,
    client_query: Query<Entity, With<Client>>,
    mut connected: Local<bool>,
) {
    if *connected {
        return;
    }
    *frames += 1;
    if *frames >= 3 {
        for entity in &client_query {
            commands.trigger(Connect { entity });
        }
        *connected = true;
    }
}

#[derive(Resource)]
struct StressUkey(String);

fn send_hello(
    mut commands: Commands,
    mut client_query: Query<
        (Entity, &mut MessageSender<HelloMessage>),
        (With<Connected>, Without<StressHelloSent>),
    >,
    ukey: Option<Res<StressUkey>>,
) {
    let Some(ukey) = ukey else {
        return;
    };
    for (entity, mut sender) in &mut client_query {
        let hello = HelloMessage {
            ukey: ukey.0.clone(),
        };
        let _ = sender.send::<GameChannel>(hello);
        commands.entity(entity).insert(StressHelloSent);
    }
}

fn build_client_app(port: u16, client_id: u64) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_millis(16))));
    app.add_plugins(StatesPlugin);
    app.add_plugins(TransformPlugin);
    app.add_plugins(ClientPlugins {
        tick_duration: Duration::from_secs_f64(1.0 / 60.0),
    });
    app.add_plugins(RaveEngineLib::common::net::ProtocolPlugin);
    app.insert_resource(StressUkey(format!("offline_stress_{client_id}")));

    let server_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), port);
    let auth = Authentication::Manual {
        server_addr,
        client_id,
        private_key: [0u8; 32],
        protocol_id: 0,
    };
    let netcode_config = client::NetcodeConfig {
        client_timeout_secs: 10,
        ..default()
    };
    app.world_mut().spawn((
        Client::default(),
        UdpIo::default(),
        NetcodeClient::new(auth, netcode_config).unwrap(),
        LocalAddr(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0)),
        PeerAddr(server_addr),
        Transport::new(PriorityConfig::default()).with_compression(CompressionConfig::LZ4),
    ));
    app.add_systems(Update, (trigger_connect, send_hello));
    app.finish();
    app
}

fn wait_for_life_update(
    server: &mut App,
    clients: &mut [App],
    mut ready: impl FnMut(&mut App, &mut [App]) -> bool,
) {
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        server.update();
        for client in clients.iter_mut() {
            client.update();
        }
        if ready(server, clients) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "timed out waiting for a player life or movement update");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn replicated_life(app: &mut App, id: u64) -> Option<(PlayerLife, Vec3)> {
    let world = app.world_mut();
    let mut query = world.query::<(&Player, &PlayerLife, &NetworkTransform)>();
    query.iter(world).find(|(player, _, _)| player.client_id == id)
        .map(|(_, life, transform)| (*life, transform.translation))
}

fn send_position(client: &mut App, generation: u32, teleport_epoch: u32, position: Vec3) {
    let world = client.world_mut();
    let mut query = world.query::<&mut MessageSender<PlayerMoveMessage>>();
    query.single_mut(world).unwrap().send::<InputChannel>(PlayerMoveMessage {
        generation,
        position,
        velocity: Vec3::ZERO,
        grounded: false,
        yaw: 0.0,
        in_first_person: false,
        in_shift_lock: false,
        teleport_epoch,
    });
}

#[test]
fn player_life_replicates_death_and_respawn_to_owner_and_observer() {
    use bevy::time::TimeUpdateStrategy;
    const OWNER: u64 = 8001;
    let port = free_port();
    let mut server = build_server_app(port);
    let mut clients = [build_client_app(port, OWNER), build_client_app(port, OWNER + 1)];
    wait_for_life_update(&mut server, &mut clients, |_, clients| {
        clients.iter_mut().all(|client| {
            replicated_life(client, OWNER).is_some_and(|(life, _)| life.is_alive())
                && replicated_life(client, OWNER + 1).is_some_and(|(life, _)| life.is_alive())
        })
    });
    let death_position = PLAYER_SPAWN_POSITION + Vec3::X;
    send_position(&mut clients[0], 0, 0, death_position);
    wait_for_life_update(&mut server, &mut clients, |_, clients| {
        clients.iter_mut().all(|client| {
            replicated_life(client, OWNER).is_some_and(|(_, pos)| pos == death_position)
        })
    });
    let send_reset = |client: &mut App, generation| {
        let world = client.world_mut();
        let mut query = world.query::<&mut MessageSender<ResetCharacterRequest>>();
        query.single_mut(world).unwrap().send::<GameChannel>(ResetCharacterRequest { generation });
    };
    send_reset(&mut clients[0], 0);
    wait_for_life_update(&mut server, &mut clients, |_, clients| {
        clients.iter_mut().all(|client| {
            replicated_life(client, OWNER).is_some_and(|(life, pos)| life.health() == 0.0 && pos == death_position)
                && replicated_life(client, OWNER + 1).is_some_and(|(life, _)| life.is_alive())
        })
    });
    send_position(&mut clients[0], 0, 0, death_position + Vec3::X);
    let mut frames = 0;
    wait_for_life_update(&mut server, &mut clients, |server, _| {
        frames += 1;
        assert_eq!(replicated_life(server, OWNER).unwrap().1, death_position);
        frames == 20
    });

    server.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
    wait_for_life_update(&mut server, &mut clients, |_, clients| {
        clients.iter_mut().all(|client| {
            replicated_life(client, OWNER).is_some_and(|(life, pos)| {
                life.generation() == 1 && life.health() == 100.0 && pos == PLAYER_SPAWN_POSITION
            })
        })
    });
    send_reset(&mut clients[0], 0);
    send_position(&mut clients[0], 0, 0, PLAYER_SPAWN_POSITION + Vec3::X);
    let mut frames = 0;
    wait_for_life_update(&mut server, &mut clients, |server, _| {
        frames += 1;
        let (life, position) = replicated_life(server, OWNER).unwrap();
        assert!(life.accepts_input(1));
        assert_eq!(position, PLAYER_SPAWN_POSITION);
        frames == 20
    });
    let new_position = PLAYER_SPAWN_POSITION + Vec3::X * 0.05;
    send_position(&mut clients[0], 1, 1, new_position);
    wait_for_life_update(&mut server, &mut clients, |_, clients| {
        clients.iter_mut().all(|client| {
            replicated_life(client, OWNER).is_some_and(|(life, pos)| life.accepts_input(1) && pos == new_position)
        })
    });
}

#[test]
fn server_ping_degrades_under_client_load() {
    let port = free_port();
    let mut server = build_server_app(port);
    let mut clients: Vec<App> = Vec::new();
    let mut worst_ever_ms = 0.0f32;
    let mut exceeded_at = None;

    for step in 0..MAX_STEPS {
        if step % WAVE_INTERVAL == 0 && clients.len() < MAX_CLIENTS {
            let wave = WAVE_SIZE.min(MAX_CLIENTS - clients.len());
            for _ in 0..wave {
                let client_id = 1000 + clients.len() as u64;
                let mut app = build_client_app(port, client_id);
                for _ in 0..3 {
                    app.update();
                }
                clients.push(app);
            }
        }

        server.update();
        for client in clients.iter_mut() {
            client.update();
        }

        if step % 30 == 0 {
            let snapshot = server.world().resource::<PingSnapshot>();
            worst_ever_ms = worst_ever_ms.max(snapshot.worst_rtt_ms);
            if snapshot.samples_ready && snapshot.worst_rtt_ms > PING_THRESHOLD_MS {
                exceeded_at = Some((
                    clients.len(),
                    snapshot.worst_rtt_ms,
                    snapshot.connected_clients,
                ));
                break;
            }
        }
    }

    let snapshot = server.world().resource::<PingSnapshot>();
    println!(
        "STRESS RESULT: launched {} clients, {} connected, worst ping ever {:.1}ms, final ping {:.1}ms{}",
        clients.len(),
        snapshot.connected_clients,
        worst_ever_ms,
        snapshot.worst_rtt_ms,
        match exceeded_at {
            Some((n, ms, c)) => format!(
                " -> ping exceeded {}ms at {} clients ({} connected, {:.1}ms)",
                PING_THRESHOLD_MS, n, c, ms
            ),
            None => format!(
                " -> ping never exceeded {}ms within cap of {} clients",
                PING_THRESHOLD_MS, MAX_CLIENTS
            ),
        }
    );

    assert!(
        snapshot.connected_clients >= 2,
        "expected at least 2 clients to connect, got {}",
        snapshot.connected_clients
    );
}
