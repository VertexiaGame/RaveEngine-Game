use super::*;
use crate::{
    client::{
        LocalPlayer,
        tool_scripts::{PendingToolActivation, dispatch_activation},
    },
    common::{
        core::vrtx::VrtxScript,
        game::{
            detectors::Folder,
            tools::{StarterPack, new_tool},
        },
        net::{
            messages::{ActivateToolRequest, GameChannel, ToggleToolRequest},
            player_life::PlayerLife,
            tool_loadout::ToolLoadout,
        },
    },
    scripting::{
        ecs::{RemoteEvent, ServerScript, WorkspaceRoot},
        plugin::ScriptingPlugin,
        userdata::{mouse::CursorRay, ray::Ray},
        vm::{
            client_vm::ClientScriptVM,
            server_vm::{ServerScriptVM, WorldRef},
        },
    },
    server::{ClientPlayerMap, player::tools},
    studio::ui::resources::{
        InEditorPlaytestClient, start_playtest_client_scripts, stop_playtest_client_scripts,
    },
};
use avian3d::prelude::*;
use mlua::Lua;
use std::net::SocketAddr;

fn configure_guest(guest: &mut App) {
    guest
        .add_plugins(ScriptingPlugin)
        .init_resource::<CursorRay>()
        .init_resource::<PendingToolActivation>()
        .add_observer(start_playtest_client_scripts)
        .add_observer(stop_playtest_client_scripts)
        .add_systems(PostUpdate, dispatch_activation);
}

fn connect_second(first: &App, connection: Entity) -> (App, Entity) {
    let address: SocketAddr = first.world().get::<PeerAddr>(connection).unwrap().0;
    let mut guest = new_guest();
    configure_guest(&mut guest);
    let connection = connect_guest(&mut guest, address, 2);
    (guest, connection)
}

fn send_toggle(guest: &mut App, connection: Entity, slot: u32) {
    let world = guest.world_mut();
    let generation = world
        .query_filtered::<&PlayerLife, With<LocalPlayer>>()
        .single(world)
        .unwrap()
        .generation();
    world
        .get_mut::<MessageSender<ToggleToolRequest>>(connection)
        .unwrap()
        .send::<GameChannel>(ToggleToolRequest { generation, slot });
}

fn lua(app: &mut App) -> Lua {
    let world = app.world_mut();
    let lua = world
        .get_resource::<ClientScriptVM>()
        .map(|vm| vm.lua.clone())
        .unwrap_or_else(|| world.resource::<ServerScriptVM>().lua.clone());
    lua.set_app_data(WorldRef(world));
    lua
}

fn equip_count(app: &mut App) -> u32 {
    lua(app)
        .globals()
        .get::<Option<u32>>("equips")
        .unwrap()
        .unwrap_or(0)
}

fn pump(
    host: &mut App,
    guests: &mut [&mut App],
    mut ready: impl FnMut(&mut App, &mut [&mut App]) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        host.update();
        for guest in guests.iter_mut() {
            guest.update();
        }
        if ready(host, guests) {
            break;
        }
        assert!(Instant::now() < deadline, "cursor aim test timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn two_players_send_cursor_aim_and_keep_server_activation() {
    let (mut host, mut first, first_connection) = setup_network_pair_with(|host, guest| {
        host.add_plugins((TransformPlugin, PhysicsPlugins::default(), ScriptingPlugin))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                TEST_TICK_DURATION,
            ))
            .insert_resource(ServerScriptVM::new())
            .init_resource::<ClientPlayerMap>()
            .init_resource::<Assets<Mesh>>()
            .add_message::<AssetEvent<Mesh>>()
            .init_resource::<avian3d::collider_tree::ColliderTreeDiagnostics>()
            .init_resource::<avian3d::collision::CollisionDiagnostics>()
            .init_resource::<avian3d::dynamics::solver::SolverDiagnostics>()
            .init_resource::<avian3d::spatial_query::SpatialQueryDiagnostics>()
            .add_systems(
                Update,
                tools::prepare_backpacks
                    .after(crate::scripting::plugin::player_life::prepare_characters)
                    .before(crate::scripting::plugin::discover_and_run_server_scripts),
            )
            .add_systems(
                Update,
                (
                    tools::handle_tool_toggles,
                    tools::sync_tool_inventories,
                    tools::handle_tool_activation,
                    crate::scripting::remote_event::receive,
                )
                    .chain()
                    .after(crate::scripting::plugin::trigger_run_service_events),
            );
        configure_guest(guest);
    });
    let (mut second, second_connection) = connect_second(&first, first_connection);
    for (guest, connection) in [
        (&mut first, first_connection),
        (&mut second, second_connection),
    ] {
        assert!(!guest.world().contains_resource::<ClientScriptVM>());
        guest
            .world_mut()
            .entity_mut(connection)
            .insert(InEditorPlaytestClient);
    }
    let world = host.world_mut();
    let workspace = world.spawn((Name::new("Workspace"), WorkspaceRoot)).id();
    world.spawn((
        Name::new("Players"),
        components::PlayersServiceContainer::default(),
        Replicate::default(),
    ));
    let folder = world
        .spawn((
            Name::new("Surfaces"),
            Folder,
            Transform::IDENTITY,
            ChildOf(workspace),
        ))
        .id();
    for (name, position) in [("East", Vec3::X * 5.0), ("North", Vec3::NEG_Z * 5.0)] {
        world.spawn((
            Name::new(name),
            Brick,
            ChildOf(folder),
            Transform::from_translation(position),
            RigidBody::Static,
            Collider::cuboid(1.0, 1.0, 1.0),
        ));
    }
    world.spawn(ServerScript {
        code: r#"
            local remote = Instance.new("RemoteEvent", workspace)
            remote.Name = "CursorRay"
            remote.OnServerEvent:Connect(function(player, origin, direction)
                local character = player.Character
                assert(character.Humanoid.Health > 0)
                local tool = assert(character:FindFirstChild("Cursor Tool"))
                assert(tool:IsA("Tool") and tool.Enabled)
                assert(direction.Magnitude == 1)

                local params = RaycastParams.new()
                params.FilterDescendantsInstances = {character, tool}
                local result = workspace:Raycast(origin, direction * 250, params)
                local surface = result and result.Instance.Name or "miss"
                _G.report = player.Name .. ":" .. surface
                _G.distance = result and result.Distance
                _G.position = result and result.Position
                _G.normal = result and result.Normal
            end)
        "#
        .into(),
        ..default()
    });

    let pack = world.spawn((StarterPack, DisableReplicateHierarchy)).id();
    let mut tool = new_tool(Transform::IDENTITY, true);
    tool.name = "Cursor Tool".into();
    let client = r#"
        local tool = script.Parent
        local mouse
        tool.Equipped:Connect(function(equippedMouse)
            assert(equippedMouse == game:GetService("Players").LocalPlayer:GetMouse())
            _G.equips = (_G.equips or 0) + 1
            mouse = equippedMouse
        end)
        tool.Unequipped:Connect(function()
            _G.unequips = (_G.unequips or 0) + 1
            mouse = nil
        end)
        tool.Activated:Connect(function(...)
            assert(select('#', ...) == 0)
            local ray = mouse.UnitRay
            workspace.CursorRay:FireServer(ray.Origin, ray.Direction)
        end)
    "#;
    tool.scripts = vec![
        VrtxScript {
            name: "Aim".into(),
            script_type: 1,
            code: client.into(),
            enabled: true,
            parent_name: None,
        },
        VrtxScript {
            name: "Legacy".into(),
            script_type: 0,
            code: r##"
            script.Parent.Activated:Connect(function(...)
                assert(select("#", ...) == 0)
                _G.activations = (_G.activations or 0) + 1
            end)
        "##
            .into(),
            enabled: true,
            parent_name: None,
        },
    ];
    tools::load_tools(&mut world.commands(), pack, vec![tool]);
    world.flush();

    for (index, name) in [(1, "Alice"), (2, "Bob")] {
        let player = world
            .spawn((
                Name::new(name),
                components::Player {
                    client_id: index,
                    username: name.into(),
                    ..default()
                },
                Transform::IDENTITY,
                PlayerLife::default(),
                ToolLoadout::default(),
                Replicate::default(),
            ))
            .id();
        world
            .resource_mut::<ClientPlayerMap>()
            .0
            .insert(PeerId::Netcode(index).to_bits(), player);
    }

    let mut guests = [&mut first, &mut second];
    pump(&mut host, &mut guests, |_, guests| {
        guests.iter_mut().all(|guest| {
            let world = guest.world_mut();
            world.query::<&RemoteEvent>().iter(world).count() == 1
                && world
                    .query::<(&components::Player, &ToolLoadout)>()
                    .iter(world)
                    .filter(|(_, loadout)| loadout.name(0) == Some("Cursor Tool"))
                    .count()
                    == 2
        })
    });
    for (guest, id) in guests.iter_mut().zip([1, 2]) {
        let world = guest.world_mut();
        world.spawn((Name::new("Workspace"), WorkspaceRoot));
        let player = world
            .query::<(Entity, &components::Player)>()
            .iter(world)
            .find_map(|(entity, player)| (player.client_id == id).then_some(entity))
            .unwrap();
        world.entity_mut(player).insert(LocalPlayer);
    }
    send_toggle(guests[0], first_connection, 0);
    send_toggle(guests[1], second_connection, 0);
    pump(&mut host, &mut guests, |_, guests| {
        guests.iter_mut().all(|guest| equip_count(guest) == 1)
    });

    for (guest, direction, expected, count) in [
        (0, Vec3::X, "Alice:East", 1),
        (1, Vec3::NEG_Z, "Bob:North", 2),
        (0, Vec3::Y, "Alice:miss", 3),
    ] {
        let world = guests[guest].world_mut();
        let (player, life, loadout) = world
            .query_filtered::<(Entity, &PlayerLife, &ToolLoadout), With<LocalPlayer>>()
            .single(world)
            .unwrap();
        let request = ActivateToolRequest {
            generation: life.generation(),
            tool: loadout.equipped_id().unwrap(),
        };
        world.resource_mut::<CursorRay>().0 = Some((
            player,
            Ray {
                origin: Vec3::ZERO,
                direction,
            },
        ));
        world.resource_mut::<PendingToolActivation>().0 = Some(request);
        pump(&mut host, &mut guests, |host, _| {
            let globals = lua(host).globals();
            globals.get::<Option<String>>("report").unwrap().as_deref() == Some(expected)
                && globals.get::<Option<i32>>("activations").unwrap() == Some(count)
        });
        let host_lua = lua(&mut host);
        if count == 3 {
            assert!(
                host_lua
                    .globals()
                    .get::<Option<f32>>("distance")
                    .unwrap()
                    .is_none()
            );
        } else {
            let distance: f32 = host_lua.globals().get("distance").unwrap();
            assert!((distance - 4.5 / 0.28).abs() < 0.001);
            host_lua
                .load("assert((position.Magnitude - distance) < 0.001 and normal.Magnitude == 1)")
                .exec()
                .unwrap();
        }
    }

    send_toggle(guests[0], first_connection, 0);
    pump(&mut host, &mut guests, |_, guests| {
        lua(guests[0])
            .globals()
            .get::<Option<u32>>("unequips")
            .unwrap()
            == Some(1)
    });
    send_toggle(guests[0], first_connection, 0);
    pump(&mut host, &mut guests, |_, guests| {
        equip_count(guests[0]) == 2
    });
    assert_eq!(equip_count(guests[1]), 1);

    lua(&mut host)
        .load(
            r#"
        local origin = Vector3.new(0, 0, 0)
        local params = RaycastParams.new()
        assert(workspace:Raycast(origin, Vector3.new(10, 0, 0)) == nil)
        params.FilterDescendantsInstances = {workspace.Surfaces}
        assert(workspace:Raycast(origin, Vector3.new(30, 0, 0), params) == nil)
        params.FilterType = Enum.RaycastFilterType.Include
        assert(workspace:Raycast(origin, Vector3.new(30, 0, 0), params).Instance.Name == "East")
    "#,
        )
        .exec()
        .unwrap();

    let alice = host.world().resource::<ClientPlayerMap>().0[&PeerId::Netcode(1).to_bits()];
    host.world_mut()
        .get_mut::<PlayerLife>(alice)
        .unwrap()
        .respawn(Vec3::ZERO);
    pump(&mut host, &mut guests, |_, guests| {
        let world = guests[0].world_mut();
        world
            .query_filtered::<(&PlayerLife, &ToolLoadout), With<LocalPlayer>>()
            .single(world)
            .is_ok_and(|(life, loadout)| {
                life.generation() == 1
                    && loadout.name(0) == Some("Cursor Tool")
                    && loadout.equipped_id().is_none()
            })
    });
    send_toggle(guests[0], first_connection, 0);
    pump(&mut host, &mut guests, |_, guests| {
        equip_count(guests[0]) == 3
    });
    assert_eq!(equip_count(guests[1]), 1);

    guests[0]
        .world_mut()
        .entity_mut(first_connection)
        .remove::<InEditorPlaytestClient>();
    guests[0].world_mut().flush();
    assert!(!guests[0].world().contains_resource::<ClientScriptVM>());
    assert_eq!(equip_count(guests[1]), 1);

    guests[0]
        .world_mut()
        .entity_mut(first_connection)
        .insert(InEditorPlaytestClient);
    guests[0].world_mut().flush();
    assert!(guests[0].world().contains_resource::<ClientScriptVM>());
    assert_eq!(equip_count(guests[0]), 0);
}
