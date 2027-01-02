pub mod api;
pub mod auth;
pub mod avatar;
pub mod components;
pub mod messages;
pub mod netcode;
pub mod player_life;
pub mod tool_loadout;

use bevy::prelude::*;
use lightyear::prelude::*;
use std::time::Duration;

pub struct ProtocolPlugin;

impl Plugin for ProtocolPlugin {
    fn build(&self, app: &mut App) {
        register_protocol(app);
    }
}

pub fn register_protocol(app: &mut App) {
    app.register_type::<components::Player>();
    app.register_type::<components::NetworkTransform>();
    app.register_type::<avatar::AvatarAppearance>();
    app.register_type::<components::PlayersServiceContainer>();
    app.register_type::<components::LightingServiceContainer>();
    app.register_type::<components::AssetServiceContainer>();

    app.add_channel::<messages::GameChannel>(ChannelSettings {
        mode: ChannelMode::OrderedReliable(ReliableSettings::default()),
        ..default()
    })
    .add_direction(lightyear::prelude::NetworkDirection::ClientToServer)
    .add_direction(lightyear::prelude::NetworkDirection::ServerToClient);

    app.add_channel::<messages::InputChannel>(ChannelSettings {
        mode: ChannelMode::SequencedUnreliable,
        send_frequency: Duration::from_secs_f64(1.0 / 60.0),
        ..default()
    })
    .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.component::<components::Player>().replicate();
    app.component::<player_life::PlayerLife>().replicate();
    app.component::<crate::common::game::bricks::components::SpawnLocation>()
        .replicate();
    app.component::<avatar::AvatarAppearance>().replicate();
    app.component::<components::NetworkTransform>().replicate();
    app.component::<components::PlayersServiceContainer>()
        .replicate();
    app.component::<components::LightingServiceContainer>()
        .replicate();
    app.component::<components::AssetServiceContainer>()
        .replicate();
    app.component::<crate::common::game::assets::components::Image>()
        .replicate();
    app.register_type::<crate::common::game::assets::components::ImageFace>();
    app.component::<crate::common::game::assets::components::Mesh>()
        .replicate();
    app.component::<crate::common::game::assets::components::Texture>()
        .replicate();
    app.component::<Name>().replicate_filtered::<Or<(
        With<crate::common::game::bricks::components::Brick>,
        With<crate::common::game::assets::components::Mesh>,
        With<crate::common::game::assets::components::Texture>,
        With<crate::common::game::tools::Tool>,
        With<crate::scripting::ecs::RemoteEvent>,
        With<crate::common::game::tools::StarterPack>,
        With<crate::common::game::tools::Backpack>,
        With<crate::common::game::detectors::ClickDetector>,
        With<crate::common::game::detectors::Model>,
        With<crate::common::game::detectors::Folder>,
    )>>();
    app.component::<crate::common::game::tools::Tool>().replicate();
    app.component::<crate::common::game::tools::StarterPack>().replicate();
    app.component::<crate::common::game::tools::Backpack>().replicate();
    app.component::<crate::common::game::detectors::ClickDetector>().replicate();
    app.component::<crate::common::game::detectors::DragFrame>().replicate();
    app.component::<crate::common::game::detectors::Model>().replicate();
    app.component::<crate::common::game::detectors::Folder>().replicate();
    app.component::<crate::common::game::assets::components::TexturePixels>()
        .replicate();
    app.component::<crate::common::game::assets::components::Sound>()
        .replicate();
    app.component::<crate::common::game::bricks::components::Brick>()
        .replicate();
    app.component::<crate::common::game::bricks::components::BrickShapeComponent>()
        .replicate();
    app.component::<crate::common::game::bricks::components::BrickPhysics>()
        .replicate();
    app.component::<crate::common::game::bricks::components::BrickColor>()
        .replicate();
    app.component::<crate::common::game::bricks::components::BrickStuds>()
        .replicate();
    app.component::<crate::common::game::bricks::components::BrickMaterial>()
        .replicate();
    app.component::<crate::scripting::ecs::RemoteEvent>().replicate();
    app.component::<crate::scripting::ecs::LocalScript>()
        .replicate();
    app.component::<crate::scripting::ecs::ModuleScript>()
        .replicate();
    app.component::<tool_loadout::ToolLoadout>().replicate();
    app.component::<crate::common::game::tools::EquippedTool>().replicate();
    app.component::<components::ReplicatedLighting>().replicate();
    app.component::<components::ReplicatedDisableBevels>().replicate();

    app.register_message::<messages::PlayerMoveMessage>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.register_message::<messages::ResetCharacterRequest>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.register_message::<messages::HelloMessage>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.register_message::<messages::KickMessage>()
        .add_direction(lightyear::prelude::NetworkDirection::ServerToClient);

    app.register_message::<messages::AuthSuccessMessage>()
        .add_direction(lightyear::prelude::NetworkDirection::ServerToClient);

    app.register_message::<messages::ChatSendMessage>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.register_message::<messages::ChatBroadcastMessage>()
        .add_direction(lightyear::prelude::NetworkDirection::ServerToClient);

    app.register_message::<messages::PlayerSoundRequest>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.register_message::<messages::PlayerSoundBroadcast>()
        .add_direction(lightyear::prelude::NetworkDirection::ServerToClient);

    app.register_message::<messages::AvatarAssetRequest>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);

    app.register_message::<messages::AvatarAssetUrl>()
        .add_direction(lightyear::prelude::NetworkDirection::ServerToClient);

    app.register_message::<crate::scripting::remote_event::RemoteEventRequest>()
        .add_map_entities()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);
    app.register_message::<messages::ActivateToolRequest>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);
    app.register_message::<messages::ToggleToolRequest>()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);
    app.register_message::<crate::common::game::detectors::DetectorInput>()
        .add_map_entities()
        .add_direction(lightyear::prelude::NetworkDirection::ClientToServer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::game::assets::components::{Texture, TexturePixels};
    use crate::common::game::bricks::components::Brick;
    use lightyear::prelude::{client, server};
    use std::net::UdpSocket;
    use std::time::Instant;

    #[path = "cursor_aim_tests.rs"]
    mod cursor_aim_tests;

    const TEST_TICK_DURATION: Duration = Duration::from_nanos(16_666_667);
    const TEST_PRIVATE_KEY: [u8; 32] = [27; 32];

    fn setup_network_pair() -> (App, App, Entity) {
        setup_network_pair_with(|_, _| {})
    }

    fn setup_network_pair_with(configure: impl FnOnce(&mut App, &mut App)) -> (App, App, Entity) {
        let address = UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let mut host = App::new();
        host.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins(server::ServerPlugins {
                tick_duration: TEST_TICK_DURATION,
            })
            .add_plugins(ProtocolPlugin)
            .add_observer(|trigger: On<Add, Connected>, mut commands: Commands| {
                commands.entity(trigger.entity).insert(ReplicationSender);
            });
        let mut guest = new_guest();
        configure(&mut host, &mut guest);
        host.finish();
        host.cleanup();
        let listener = host
            .world_mut()
            .spawn((
                server::Server::default(),
                server::ServerUdpIo::default(),
                LocalAddr(address),
                server::NetcodeServer::new(server::NetcodeConfig {
                    private_key: TEST_PRIVATE_KEY,
                    ..default()
                }),
                Transport::new(PriorityConfig::default()),
            ))
            .id();
        host.world_mut().trigger(server::Start { entity: listener });

        let connection = connect_guest(&mut guest, address, 1);
        (host, guest, connection)
    }

    fn new_guest() -> App {
        let mut guest = App::new();
        guest
            .add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins(client::ClientPlugins {
                tick_duration: TEST_TICK_DURATION,
            })
            .add_plugins(ProtocolPlugin);
        guest
    }

    fn connect_guest(guest: &mut App, address: std::net::SocketAddr, client_id: u64) -> Entity {
        guest.finish();
        guest.cleanup();
        let auth = Authentication::Manual {
            server_addr: address,
            client_id,
            private_key: TEST_PRIVATE_KEY,
            protocol_id: 0,
        };
        let connection = guest
            .world_mut()
            .spawn((
                client::Client::default(),
                client::NetcodeClient::new(auth, client::NetcodeConfig::default()).unwrap(),
                Transport::new(PriorityConfig::default()),
                UdpIo::default(),
                LocalAddr("127.0.0.1:0".parse().unwrap()),
                PeerAddr(address),
            ))
            .id();
        guest
            .world_mut()
            .trigger(client::Connect { entity: connection });

        connection
    }

    #[test]
    fn server_script_lighting_replicates_to_connected_and_late_clients() {
        use crate::client::sky::lighting::apply_server_lighting;
        use crate::common::core::vrtx::{FORMAT_VERSION, VrtxFileState, VrtxLighting, VrtxSettings};
        use crate::common::game::lighting::LightingConfig;
        use crate::scripting::ecs::ServerScript;
        use crate::scripting::vm::server_vm::ServerScriptVM;
        use crate::server::plugin::sync_server_lighting;
        use crate::server::{ServerSettings, map::load_map};
        use components::{LightingServiceContainer, ReplicatedDisableBevels, ReplicatedLighting};

        fn server_disables_bevels(world: &mut World) -> bool {
            world.query_filtered::<(), (With<ReplicatedDisableBevels>, With<Replicated>)>()
                .iter(world)
                .next()
                .is_some()
        }

        fn configure_guest(guest: &mut App) {
            guest.init_resource::<LightingConfig>().add_systems(
                PreUpdate,
                apply_server_lighting.after(ReplicationSystems::Receive),
            );
        }

        let map_path = std::env::temp_dir().join(format!(
            "vrtx_network_lighting_{}.vrtx",
            std::process::id()
        ));
        let map = VrtxFileState {
            version: FORMAT_VERSION,
            gravity: Vec3::ZERO,
            settings: VrtxSettings {
                ssao: false,
                bloom: false,
                show_studs: false,
                disable_all_bevels: true,
            },
            lighting: VrtxLighting {
                time_of_day: 7.0,
                ..default()
            },
            players: default(),
            camera_transform: Transform::IDENTITY,
            tools: Vec::new(),
            bricks: Vec::new(),
            scripts: Vec::new(),
            images: Vec::new(),
            meshes: Vec::new(),
            textures: Vec::new(),
            sounds: Vec::new(),
        };
        map.save_to_file(map_path.to_str().unwrap()).unwrap();

        let (mut host, mut guest, connection) = setup_network_pair_with(|host, guest| {
            host.init_resource::<LightingConfig>()
                .insert_resource(ServerSettings {
                    map_path: map_path.to_str().unwrap().into(),
                    port: 0,
                    bind_addr: std::net::Ipv4Addr::LOCALHOST.into(),
                    netcode_key: TEST_PRIVATE_KEY,
                    protocol_id: 0,
                    allow_unauthenticated: true,
                })
                .insert_resource(ServerScriptVM::new())
                .add_systems(Startup, load_map)
                .add_systems(
                    Update,
                    crate::scripting::plugin::discover_and_run_server_scripts,
                )
                .add_systems(
                    PostUpdate,
                    sync_server_lighting.before(ReplicationSystems::Send),
                );
            configure_guest(guest);
        });
        host.world_mut().spawn((
            LightingServiceContainer,
            ReplicatedLighting(LightingConfig::default()),
            Replicate::default(),
        ));
        let authored_lighting = LightingConfig::from(map.lighting);
        step_until(&mut host, &mut guest, |world| {
            world.resource::<LightingConfig>() == &authored_lighting && server_disables_bevels(world)
        });
        std::fs::remove_file(map_path).unwrap();

        host.world_mut().spawn(ServerScript {
            code: r#"
                local lighting = game:GetService("Lighting")
                assert(lighting.ClockTime == 7)
                lighting.TimeOfDay = "22:30:00"
                lighting.NightAmbient = Color3.fromRGB(90, 100, 150)
                lighting.CloudWindVelocity = Vector3.new(5, 0, -3)
            "#
            .to_owned(),
            ..default()
        });
        step_until(&mut host, &mut guest, |world| {
            let lighting = world.resource::<LightingConfig>();
            lighting.time_of_day == 22.5
                && lighting.cloud_wind_velocity == Vec3::new(5.0, 0.0, -3.0)
        });
        let expected = host.world().resource::<LightingConfig>().clone();
        assert_eq!(guest.world().resource::<LightingConfig>(), &expected);

        let address = guest.world().get::<PeerAddr>(connection).unwrap().0;
        let mut late_guest = new_guest();
        configure_guest(&mut late_guest);
        connect_guest(&mut late_guest, address, 2);
        step_until(&mut host, &mut late_guest, |world| {
            world.resource::<LightingConfig>() == &expected && server_disables_bevels(world)
        });

        host.world_mut().spawn(ServerScript {
            code: "Lighting.FogDensity = 2.5".into(),
            ..default()
        });
        for connected_guest in [&mut guest, &mut late_guest] {
            step_until(&mut host, connected_guest, |world| {
                world.resource::<LightingConfig>().fog_density == 2.5
            });
        }

        guest.world_mut().trigger(client::Disconnect { entity: connection });
        step_until(&mut host, &mut guest, |world| {
            world.resource::<LightingConfig>() == &LightingConfig::default()
                && !server_disables_bevels(world)
        });
        assert_eq!(host.world().resource::<LightingConfig>().fog_density, 2.5);
    }

    fn step_until(host: &mut App, guest: &mut App, mut condition: impl FnMut(&mut World) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            host.update();
            guest.update();
            if condition(guest.world_mut()) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "expected state did not reach the client"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn scripted_workspace_part_replicates_its_size_and_position() {
        use crate::common::game::assets::MeshAssetCache;
        use crate::common::game::physics::PhysicsSimulationPlugin;
        use crate::scripting::ecs::{ServerScript, WorkspaceRoot};
        use crate::scripting::plugin::ScriptingPlugin;
        use crate::scripting::vm::server_vm::ServerScriptVM;

        let (mut host, mut guest, _) = setup_network_pair_with(|host, guest| {
            host.add_plugins((TransformPlugin, PhysicsSimulationPlugin, ScriptingPlugin))
                .init_resource::<Assets<Mesh>>()
                .init_resource::<MeshAssetCache>()
                .add_message::<AssetEvent<Mesh>>()
                .init_resource::<avian3d::collider_tree::ColliderTreeDiagnostics>()
                .init_resource::<avian3d::collision::CollisionDiagnostics>()
                .init_resource::<avian3d::dynamics::solver::SolverDiagnostics>()
                .init_resource::<avian3d::spatial_query::SpatialQueryDiagnostics>()
                .insert_resource(ServerScriptVM::new())
                .insert_resource(crate::server::ServerSettings {
                    map_path: String::new(),
                    port: 0,
                    bind_addr: std::net::Ipv4Addr::LOCALHOST.into(),
                    netcode_key: [0; 32],
                    protocol_id: 0,
                    allow_unauthenticated: true,
                })
                .add_systems(
                    PostUpdate,
                    crate::server::player::sync_transforms_to_network.before(ReplicationSystems::Send),
                );
            guest.add_observer(crate::client::on_network_transform_added)
                .init_resource::<crate::client::ReplicationStats>()
                .add_systems(Update, crate::client::interpolate_remote_transforms);
        });
        host.world_mut().spawn(WorkspaceRoot);
        host.world_mut().spawn(ServerScript {
            code: r#"
                local p = Instance.new("Part", game.Workspace)
                p.Size = Vector3.new(3, 3, 3)
                p.Position = Vector3.new(0, 10, 0)
            "#.to_owned(),
            ..default()
        });

        step_until(&mut host, &mut guest, |world| {
            world.query_filtered::<&Transform, With<Brick>>().iter(world).any(|transform| {
                transform.scale == Vec3::new(0.75, 3.0, 1.5)
                    && transform.translation.abs_diff_eq(Vec3::Y * 2.8, 1e-5)
            })
        });
    }

    #[test]
    fn detectors_replicate_and_dispatch_validated_pointer_input() {
        use crate::common::game::detectors::{ClickDetector, DetectorInput, DragFrame, PointerAction, PointerRay};
        use crate::scripting::testing::{global, run_script, test_vm};
        use crate::scripting::userdata::instance::Instance;
        use crate::scripting::vm::server_vm::ServerScriptVM;
        use avian3d::prelude::{Collider, PhysicsPlugins, RigidBody};
        use messages::GameChannel;

        let (mut host, mut guest, connection) = setup_network_pair_with(|host, _| {
            host.add_plugins((bevy::transform::TransformPlugin, PhysicsPlugins::default()))
                .init_resource::<Assets<Mesh>>()
                .add_message::<AssetEvent<Mesh>>()
                .init_resource::<avian3d::collider_tree::ColliderTreeDiagnostics>()
                .init_resource::<avian3d::collision::CollisionDiagnostics>()
                .init_resource::<avian3d::dynamics::solver::SolverDiagnostics>()
                .init_resource::<avian3d::spatial_query::SpatialQueryDiagnostics>()
                .init_resource::<crate::server::ClientPlayerMap>()
                .add_systems(Update, crate::server::detectors::receive_detector_input);
        });
        let world = host.world_mut();
        world.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
        let player = world.spawn((player_life::PlayerLife::default(), Transform::from_xyz(0.0, 3.0, 4.0))).id();
        world.resource_mut::<crate::server::ClientPlayerMap>().0.insert(PeerId::Netcode(1).to_bits(), player);
        let part = world.spawn((
            Name::new("Target"), Brick, Transform::default(), Collider::cuboid(1.0, 1.0, 1.0),
            RigidBody::Static, Replicate::default(),
        )).id();
        let other = world.spawn((
            Name::new("Other"), Brick, Transform::from_xyz(-2.0, 0.0, 0.0),
            Collider::cuboid(1.0, 1.0, 1.0), RigidBody::Static, Replicate::default(),
        )).id();
        let vm = test_vm(world);
        for (name, entity) in [("part", part), ("other", other), ("player", player)] {
            vm.lua.globals().set(name, Instance { entity }).unwrap();
        }
        run_script(&vm, r#"
            local drag = Instance.new("DragDetector", part)
            local click = Instance.new("ClickDetector", other)
            assert(part.DragDetector == drag and drag:IsA("ClickDetector"))
            assert(drag:Clone().Enabled and click.DragStart == nil)
            drag.DragStyle = Enum.DragDetectorDragStyle.TranslatePlane
            drag.ResponseStyle = Enum.DragDetectorResponseStyle.Geometric
            drag.MinDragTranslation = Vector3.new(-2, 0, 0)
            drag.MaxDragTranslation = Vector3.new(2, 0, 0)
            drag.DragStart:Connect(function(who, ray, view, hit, picked, vr, modifier)
                assert(who == player and picked == part and vr == nil and not modifier)
                _G.started = ray.Origin.Z > 0 and view.Position.Z > 0 and hit.Position.Z >= 0
            end)
            drag.DragContinue:Connect(function(who, ray)
                _G.continued = who == player and ray.Direction.X > 0 and drag.DragFrame.Position.X > 0
            end)
            drag.DragEnd:Connect(function(who) _G.ended = who == player end)
            click.MouseClick:Connect(function(who) _G.clicked = who == player end)
            click.RightMouseClick:Connect(function(who) _G.right = who == player end)
            click.MouseHoverEnter:Connect(function(who) _G.entered = who == player end)
            click.MouseHoverLeave:Connect(function(who) _G.left = who == player end)
        "#);
        world.insert_resource(vm);

        let mut detectors = None;
        step_until(&mut host, &mut guest, |world| {
            let mut query = world.query::<(Entity, &ClickDetector, &ChildOf)>();
            let mut click = None;
            let mut drag = None;
            for (entity, detector, parent) in query.iter(world) {
                if world.get::<Brick>(parent.parent()).is_some() {
                    if detector.drag.is_some() {
                        drag = Some(entity);
                    } else {
                        click = Some(entity);
                    }
                }
            }
            detectors = click.zip(drag);
            detectors.is_some()
        });
        let (click, drag) = detectors.unwrap();
        let origin = Vec3::new(0.0, 3.0, 4.0);
        let ray = |point: Vec3| PointerRay {
            origin,
            direction: Dir3::new(point - origin).unwrap(),
            view: Quat::IDENTITY,
            modifier: false,
            touch: false,
        };
        let click_ray = ray(Vec3::new(-2.0, 0.0, 0.0));
        let drag_ray = ray(Vec3::ZERO);
        let moved_ray = ray(Vec3::X);
        let mut sender = guest.world_mut().get_mut::<MessageSender<DetectorInput>>(connection).unwrap();
        for (action, ray, target) in [
            (PointerAction::Press, click_ray, drag),
            (PointerAction::Release, click_ray, drag),
            (PointerAction::Press, click_ray, click),
            (PointerAction::Release, click_ray, click),
            (PointerAction::RightPress, click_ray, click),
            (PointerAction::RightRelease, click_ray, click),
            (PointerAction::Press, drag_ray, drag),
            (PointerAction::Move, moved_ray, drag),
            (PointerAction::Release, moved_ray, drag),
        ] {
            sender.send::<GameChannel>(DetectorInput { generation: 0, ray: Some(ray), action, target: Some(target) });
        }
        step_until(&mut host, &mut guest, |world| world.get::<DragFrame>(drag)
            .is_some_and(|frame| frame.translation.x > 0.0));
        let vm = host.world().resource::<ServerScriptVM>();
        for flag in ["started", "continued", "ended", "clicked", "right", "entered", "left"] {
            assert!(global::<bool>(vm, flag), "{flag}");
        }
        assert!((host.world().get::<Transform>(part).unwrap().translation.x - 0.56).abs() < 0.001);
    }

    #[test]
    fn server_replicates_texture_creation_update_and_removal() {
        let (mut host, mut guest, _) = setup_network_pair();
        let world = host.world_mut();
        let parent = world.spawn((Brick, Replicate::default())).id();
        let mut pixels = TexturePixels {
            width: 16,
            height: 16,
            rgba: vec![181; 16 * 16 * 4],
        };
        let texture = world
            .spawn((
                Name::new("Paint"),
                Texture::default(),
                pixels.clone(),
                ChildOf(parent),
                Replicate::default(),
            ))
            .id();

        step_until(&mut host, &mut guest, |world| {
            let mut query =
                world.query_filtered::<(&TexturePixels, &ChildOf, &Name), With<Texture>>();
            query.single(world).is_ok_and(|(received, child, name)| {
                received == &pixels
                    && name.as_str() == "Paint"
                    && world.get::<Brick>(child.parent()).is_some()
            })
        });
        pixels.rgba.fill(38);
        host.world_mut().entity_mut(texture).insert(pixels.clone());
        step_until(&mut host, &mut guest, |world| {
            world
                .query::<&TexturePixels>()
                .single(world)
                .is_ok_and(|received| received == &pixels)
        });
        host.world_mut().despawn(texture);
        step_until(&mut host, &mut guest, |world| {
            world.query::<&Texture>().iter(world).count() == 0
        });
    }

    #[test]
    fn tool_toggle_updates_the_replicated_look_and_keeps_the_hotbar_item() {
        use crate::client::{NeedsCharacterVisuals, PlayerVisualChild, attach_character_visuals};
        use crate::client::avatar::{AvatarVisualState, ClientAvatarStore, apply_look};
        use crate::client::player::animation::{AVATAR_STUD_SCALE, pose_avatar_limbs, raised_left_arm, left_hand_grip};
        use crate::client::player::loader::{AvatarBodyAssets, AvatarBodyPart};
        use crate::common::game::tools::{EquippedTool, StarterPack, new_tool};
        use crate::server::{ClientPlayerMap, player::tools::{handle_tool_activation, handle_tool_toggles, load_tools, prepare_backpacks, sync_tool_inventories}};
        use avatar::AvatarAppearance;
        use messages::{ActivateToolRequest, GameChannel, ToggleToolRequest};
        use player_life::PlayerLife;
        use tool_loadout::ToolLoadout;

        let (mut host, mut guest, connection) = setup_network_pair_with(|host, guest| {
            host.add_plugins((bevy::transform::TransformPlugin, crate::common::game::physics::PhysicsSimulationPlugin))
            .insert_resource(crate::server::ServerSettings {
                map_path: String::new(),
                port: 0,
                bind_addr: std::net::Ipv4Addr::LOCALHOST.into(),
                netcode_key: [0; 32],
                protocol_id: 0,
                allow_unauthenticated: true,
            })
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
            .init_resource::<Assets<Mesh>>()
            .add_message::<AssetEvent<Mesh>>()
            .init_resource::<crate::common::game::assets::MeshAssetCache>()
            .init_resource::<avian3d::collider_tree::ColliderTreeDiagnostics>()
            .init_resource::<avian3d::collision::CollisionDiagnostics>()
            .init_resource::<avian3d::dynamics::solver::SolverDiagnostics>()
            .init_resource::<avian3d::spatial_query::SpatialQueryDiagnostics>();
            guest.add_plugins(bevy::transform::TransformPlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
            .init_resource::<ClientAvatarStore>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(AvatarBodyAssets {
                parts: vec![AvatarBodyPart {
                    name: "LeftArm",
                    mesh: default(),
                    material: default(),
                }],
            })
            .add_observer(|trigger: On<Add, components::Player>, mut commands: Commands| {
                commands.entity(trigger.entity).insert((NeedsCharacterVisuals, Transform::IDENTITY));
            })
            .add_systems(Update, (attach_character_visuals, apply_look, pose_avatar_limbs).chain());
        });
        host.init_resource::<ClientPlayerMap>()
            .add_systems(Update, (
                crate::scripting::plugin::player_life::prepare_characters, prepare_backpacks,
                crate::scripting::plugin::discover_and_run_server_scripts,
                handle_tool_toggles, sync_tool_inventories, handle_tool_activation,
            ).chain());
        let world = host.world_mut();
        let starter_pack = world.spawn((StarterPack, Replicate::default(), DisableReplicateHierarchy)).id();
        let mut authored = new_tool(Transform::from_xyz(12.0, 112.0, -7.0), true);
        authored.bricks[0].transform.translation = Vec3::new(0.5, 1.4, -0.2);
        authored.bricks[0].transform.rotation = Quat::from_rotation_y(0.6);
        let mut head = authored.bricks[0].clone();
        head.name = "Tool head".into();
        head.transform = Transform::from_xyz(-0.2, 0.9, 0.3);
        authored.bricks.push(head);
        authored.scripts.push(crate::common::core::vrtx::VrtxScript {
            name: "Use".into(), script_type: 0, parent_name: None, enabled: true,
            code: "script.Parent.Activated:Connect(function() script.Parent.Grip = CFrame.new(1, 0, 0) end)".into(),
        });
        load_tools(&mut world.commands(), starter_pack, vec![authored.clone()]);
        authored.starter_pack = false;
        let handle = authored.bricks[0].transform;
        let expected_head = authored.bricks[1].transform.translation;
        world.flush();
        let loadout = ToolLoadout::from_avatar_tool(1007);
        let vm = crate::scripting::testing::test_vm(world);
        world.insert_resource(vm);
        let player = world
            .spawn((
                AvatarAppearance {
                    tool: 1007,
                    ..default()
                },
                PlayerLife::default(),
                components::Player::default(),
                loadout,
                Replicate::default(),
            ))
            .id();
        world
            .resource_mut::<ClientPlayerMap>()
            .0
            .insert(PeerId::Netcode(1).to_bits(), player);

        let state_matches = |world: &mut World, tool, equipped| {
            world
                .query::<(&AvatarAppearance, &ToolLoadout)>()
                .single(world)
                .is_ok_and(|(avatar, loadout)| {
                    avatar.tool == tool
                        && loadout.slots()[0] == Some(1007)
                        && loadout.equipped_slot() == equipped
                })
        };
        step_until(&mut host, &mut guest, |world| {
            state_matches(world, 1007, Some(0))
        });

        let assert_no_world_tool = |guest: &mut App| {
            let world = guest.world_mut();
            assert_eq!(world.query_filtered::<&Brick, With<Replicated>>().iter(world).count(), 0);
            assert_eq!(world.query::<&crate::common::game::tools::Tool>().iter(world).count(), 0);
        };
        assert_no_world_tool(&mut guest);

        for (slot, tool, equipped) in [(0, 0, None), (0, 1007, Some(0)), (1, -1, Some(1))] {
            guest
                .world_mut()
                .get_mut::<MessageSender<ToggleToolRequest>>(connection)
                .unwrap()
                .send::<GameChannel>(ToggleToolRequest {
                    generation: 0,
                    slot,
                });
            step_until(&mut host, &mut guest, |world| {
                state_matches(world, tool, equipped)
                    && (tool >= 0 || world.query::<&EquippedTool>().single(world)
                        .is_ok_and(|tool| tool.model.as_ref().is_some_and(|model| {
                            model.bricks[0].transform.translation.abs_diff_eq(handle.translation, 1e-5)
                                && model.bricks[1].transform.translation.abs_diff_eq(expected_head, 1e-5)
                                && model.bricks[0].transform.rotation.abs_diff_eq(handle.rotation, 1e-5)
                        })))
            });
            assert_no_world_tool(&mut guest);
        }
        let expected = Transform::from_scale(Vec3::splat(AVATAR_STUD_SCALE))
            .mul_transform(raised_left_arm())
            .mul_transform(left_hand_grip())
            .mul_transform(handle);
        step_until(&mut host, &mut guest, |world| {
            let Some(tool) = world.query::<&AvatarVisualState>().iter(world).find_map(|state| state.tool) else {
                return false;
            };
            let Ok(root) = world.query_filtered::<&GlobalTransform, With<PlayerVisualChild>>().single(world) else {
                return false;
            };
            let Some(part) = world.get::<Children>(tool).and_then(|parts| parts.first()) else {
                return false;
            };
            let Some(visual) = world.get::<GlobalTransform>(*part) else {
                return false;
            };
            let offset = visual.translation() - root.translation();
            offset.abs_diff_eq(expected.translation, 1e-4)
                && visual.scale().abs_diff_eq(expected.scale, 1e-4)
        });
        guest.world_mut().get_mut::<MessageSender<ActivateToolRequest>>(connection).unwrap()
            .send::<GameChannel>(ActivateToolRequest { generation: 0, tool: -1 });
        step_until(&mut host, &mut guest, |world| {
            world.query::<&EquippedTool>().single(world).is_ok_and(|tool| {
                tool.model.as_ref().is_some_and(|model| {
                    model.bricks[0].transform.translation.abs_diff_eq(handle.translation + Vec3::X * 0.28, 1e-5)
                        && model.bricks[1].transform.translation.abs_diff_eq(expected_head + Vec3::X * 0.28, 1e-5)
                })
            })
        });
        let world = host.world_mut();
        let character = world.get::<crate::scripting::plugin::player_life::CharacterLink>(player).unwrap().model;
        let live_handle = world.get::<Children>(character).unwrap().iter()
            .find_map(|tool| crate::common::game::tools::find_handle(world, tool))
            .unwrap().0;
        let displacement = Vec3::new(0.1, 0.2, 0.3);
        world.get_mut::<Transform>(live_handle).unwrap().translation += displacement;
        let moved_handle = handle.translation + Vec3::X * 0.28 + displacement;
        step_until(&mut host, &mut guest, |world| {
            world.query::<&EquippedTool>().single(world).is_ok_and(|tool| {
                tool.model.as_ref().is_some_and(|model| {
                    model.bricks[0].transform.translation.abs_diff_eq(moved_handle, 1e-5)
                        && model.bricks[1].transform.translation.abs_diff_eq(expected_head + Vec3::X * 0.28, 1e-5)
                })
            })
        });
    }
    #[test]
    fn picking_up_a_workspace_tool_removes_the_world_geometry() {
        use crate::common::game::tools::{StarterPack, Tool, new_tool};
        use crate::common::net::{avatar::AvatarAppearance, player_life::PlayerLife, tool_loadout::ToolLoadout};
        use crate::server::player::tools::{collect_world_tools, load_tools, prepare_backpacks, sync_tool_inventories};

        let (mut host, mut guest, _) = setup_network_pair();
        host.add_systems(Update, (
            crate::scripting::plugin::player_life::prepare_characters, prepare_backpacks,
            collect_world_tools, sync_tool_inventories,
        ).chain());
        let world = host.world_mut();
        let pack = world.spawn(StarterPack).id();
        load_tools(&mut world.commands(), pack, vec![new_tool(Transform::IDENTITY, false)]);
        world.flush();
        let player = world.spawn((components::Player::default(), PlayerLife::default(), AvatarAppearance::default(),
            ToolLoadout::default(), Transform::from_xyz(100.0, 3.0, 0.0), Replicate::default())).id();
        step_until(&mut host, &mut guest, |world| {
            world.query::<&Brick>().iter(world).count() == 1 && world.query::<&Tool>().iter(world).count() == 1
        });
        assert!(guest.world_mut().query::<&Brick>().iter(guest.world()).next().is_some());
        host.world_mut().entity_mut(player).insert(Transform::IDENTITY);
        step_until(&mut host, &mut guest, |world| {
            world.query::<&Brick>().iter(world).count() == 0
                && world.query::<&Tool>().iter(world).count() == 0
                && world.query::<&ToolLoadout>().single(world).is_ok_and(|loadout| loadout.name(0) == Some("Tool"))
        });
    }

}
