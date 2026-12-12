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
    app.component::<Name>()
        .replicate_filtered::<With<crate::common::game::assets::components::Texture>>();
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
    app.component::<crate::scripting::ecs::LocalScript>()
        .replicate();
    app.component::<crate::scripting::ecs::ModuleScript>()
        .replicate();
    app.component::<tool_loadout::ToolLoadout>().replicate();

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

    app.register_message::<messages::ToggleToolRequest>()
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

    fn setup_network_pair() -> (App, App, Entity) {
        let address = UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let private_key = [27; 32];
        let tick_duration = Duration::from_secs_f64(1.0 / 60.0);
        let mut host = App::new();
        host.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins(server::ServerPlugins { tick_duration })
            .add_plugins(ProtocolPlugin)
            .add_observer(|trigger: On<Add, Connected>, mut commands: Commands| {
                commands.entity(trigger.entity).insert(ReplicationSender);
            });
        host.finish();
        host.cleanup();
        let listener = host
            .world_mut()
            .spawn((
                server::Server::default(),
                server::ServerUdpIo::default(),
                LocalAddr(address),
                server::NetcodeServer::new(server::NetcodeConfig {
                    private_key,
                    ..default()
                }),
                Transport::new(PriorityConfig::default()),
            ))
            .id();
        host.world_mut().trigger(server::Start { entity: listener });

        let mut guest = App::new();
        guest
            .add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins(client::ClientPlugins { tick_duration })
            .add_plugins(ProtocolPlugin);
        guest.finish();
        guest.cleanup();
        let auth = Authentication::Manual {
            server_addr: address,
            client_id: 1,
            private_key,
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

        (host, guest, connection)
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
        use crate::server::{ClientPlayerMap, player::tools::handle_tool_toggles};
        use avatar::AvatarAppearance;
        use messages::{GameChannel, ToggleToolRequest};
        use player_life::PlayerLife;
        use tool_loadout::ToolLoadout;

        let (mut host, mut guest, connection) = setup_network_pair();
        host.init_resource::<ClientPlayerMap>()
            .add_systems(Update, handle_tool_toggles);
        let world = host.world_mut();
        let player = world
            .spawn((
                AvatarAppearance {
                    tool: 1007,
                    ..default()
                },
                PlayerLife::default(),
                ToolLoadout::from_avatar_tool(1007),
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

        for (tool, equipped) in [(0, None), (1007, Some(0))] {
            guest
                .world_mut()
                .get_mut::<MessageSender<ToggleToolRequest>>(connection)
                .unwrap()
                .send::<GameChannel>(ToggleToolRequest {
                    generation: 0,
                    slot: 0,
                });
            step_until(&mut host, &mut guest, |world| {
                state_matches(world, tool, equipped)
            });
        }
    }
}
