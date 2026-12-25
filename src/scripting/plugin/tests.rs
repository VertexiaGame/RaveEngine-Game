use crate::common::net::components::{Player, PlayersServiceContainer};
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use crate::scripting::plugin::*;
use crate::scripting::vm::client_vm::ClientScriptVM;
use crate::scripting::vm::scheduler::{
    LuaScheduler, LuaTask, PreviousCollisions, ServiceEntities, yielded_to_wake,
};
use crate::scripting::vm::server_vm::{ServerScriptVM, WorldRef};
use avian3d::prelude::CollidingEntities;
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::{Arc, Mutex};

fn cache_app() -> App {
    let mut app = App::new();
    app.init_resource::<ServiceEntities>()
        .add_systems(Update, cache_service_entities);
    app
}

#[test]
fn discovers_service_entities() {
    let mut app = cache_app();
    let workspace = app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot)).id();
    let players = app.world_mut().spawn((Name::new("Players"), PlayersServiceContainer)).id();
    let lighting = app.world_mut().spawn((Name::new("Lighting"), crate::common::net::components::LightingServiceContainer)).id();

    app.update();

    let cache = app.world().resource::<ServiceEntities>();
    assert_eq!(cache.workspace, Some(workspace));
    assert_eq!(cache.players, Some(players));
    assert_eq!(cache.lighting, Some(lighting));
}

#[test]
fn ignores_same_named_objects_and_refreshes_recreated_services() {
    let mut app = cache_app();
    let old_workspace = app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot)).id();
    let old_players = app.world_mut().spawn((Name::new("Players"), PlayersServiceContainer)).id();
    app.world_mut().spawn((Name::new("Lighting"), crate::common::net::components::LightingServiceContainer));
    app.update();

    app.world_mut().despawn(old_workspace);
    app.world_mut().spawn(Name::new("Workspace"));
    app.world_mut().despawn(old_players);
    let workspace = app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot)).id();
    let players = app.world_mut().spawn((Name::new("Players"), PlayersServiceContainer)).id();
    app.update();

    let cache = app.world().resource::<ServiceEntities>();
    assert_eq!(cache.workspace, Some(workspace));
    assert_eq!(cache.players, Some(players));
}

fn script_app() -> App {
    let mut app = App::new();
    app.add_plugins(ScriptingPlugin);
    app.world_mut()
        .insert_resource(bevy::time::Time::<()>::default());
    app.world_mut().insert_resource(ServerScriptVM::new());
    app.world_mut().insert_resource(ClientScriptVM::new());
    app
}

#[test]
fn local_workspace_part_keeps_scripted_size_and_position() {
    use crate::common::net::components::NetworkTransform;

    let mut app = script_app();
    app.add_observer(crate::client::on_network_transform_added)
        .init_resource::<crate::client::ReplicationStats>()
        .add_systems(Update, crate::client::interpolate_remote_transforms);
    let workspace = app.world_mut().spawn(crate::scripting::ecs::WorkspaceRoot).id();
    app.world_mut().spawn(LocalScript {
        code: r#"
            local p = Instance.new("Part", game.Workspace)
            p.Size = Vector3.new(3, 3, 3)
            p.Position = Vector3.new(0, 10, 0)
            _G.part = p
        "#.to_owned(),
        ..default()
    });
    app.update();
    app.update();

    let part: LuaAnyUserData = client_global(&app, "part");
    let entity = part.borrow::<crate::scripting::userdata::instance::Instance>().unwrap().entity;
    let world = app.world();
    assert_eq!(world.get::<ChildOf>(entity).unwrap().parent(), workspace);
    let transform = world.get::<Transform>(entity).unwrap();
    assert_eq!(transform.scale, Vec3::new(0.75, 3.0, 1.5));
    assert_eq!(transform.translation, Vec3::Y * 2.8);
    assert!(world.get::<NetworkTransform>(entity).is_none());
    assert!(world.get::<lightyear::prelude::Replicate>(entity).is_none());
}

#[test]
fn cloned_scripts_only_start_after_parenting_and_keep_their_enabled_state() {
    let mut app = script_app();
    let workspace = app.world_mut()
        .spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot))
        .id();
    let template = app.world_mut().spawn((Name::new("Template"), ChildOf(workspace))).id();
    for (enabled, code) in [
        (true, "if script.Parent.Name == 'Copy' then _G.copy_ran = true end"),
        (false, "if script.Parent.Name == 'Copy' then _G.disabled_ran = true end"),
    ] {
        app.world_mut().spawn((
            Name::new("TemplateScript"),
            ChildOf(template),
            ServerScript { enabled, code: code.to_owned(), ..default() },
        ));
    }
    app.world_mut().spawn(ServerScript {
        code: r#"
            _G.copy = workspace:FindFirstChild("Template"):Clone()
            _G.copy.Name = "Copy"
            task.defer(function()
                assert(_G.copy_ran == nil)
                _G.copy.Parent = workspace
            end)
        "#.to_owned(),
        ..default()
    });

    app.update();
    assert!(matches!(server_global::<LuaValue>(&app, "copy_ran"), LuaValue::Nil));
    app.update();
    assert!(server_global::<bool>(&app, "copy_ran"));
    assert!(matches!(server_global::<LuaValue>(&app, "disabled_ran"), LuaValue::Nil));
}

fn server_global<T: FromLua>(app: &App, name: &str) -> T {
    app.world()
        .resource::<ServerScriptVM>()
        .lua
        .globals()
        .get(name)
        .unwrap()
}

fn client_global<T: FromLua>(app: &App, name: &str) -> T {
    app.world()
        .resource::<ClientScriptVM>()
        .lua
        .globals()
        .get(name)
        .unwrap()
}

#[test]
fn player_life_luau_damage_and_respawn_follow_humanoid_lifecycle() {
    use crate::common::net::player_life::PlayerLife;
    use crate::server::player::life::HealthChanges;

    let mut app = script_app();
    app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
    app.world_mut().spawn((Name::new("Players"), PlayersServiceContainer));
    app.world_mut().spawn(ServerScript {
        code: r#"
            local players = game:GetService("Players")
            _G.order = ""
            _G.health_events = {}
            _G.deaths = 0
            players.PlayerAdded:Connect(function(player)
                _G.order ..= "P"
                assert(player.Character:IsA("Model"))
                player.CharacterRemoving:Connect(function(character)
                    _G.order ..= "R"
                    assert(character == _G.original and character.Humanoid.Health == 0)
                end)
                player.CharacterAdded:Connect(function(character)
                    _G.order ..= "C"
                    assert(character == player.Character and players:GetPlayerFromCharacter(character) == player)
                    local humanoid = character:WaitForChild("Humanoid")
                    assert(humanoid == character:FindFirstChildOfClass("Humanoid"))
                    assert(humanoid.Health == 100 and humanoid.MaxHealth == 100)
                    if _G.original then
                        assert(_G.original ~= character)
                        assert(not pcall(function() return _G.old_humanoid.Health end))
                        return
                    end
                    _G.original, _G.old_humanoid = character, humanoid
                    humanoid.HealthChanged:Connect(function(health)
                        table.insert(_G.health_events, health)
                    end)
                    humanoid.StateChanged:Connect(function(old, new)
                        assert(old == Enum.HumanoidStateType.Running and new == Enum.HumanoidStateType.Dead)
                        assert(humanoid:GetState() == new)
                        _G.order ..= "S"
                    end)
                    humanoid.Died:Connect(function(...)
                        assert(select('#', ...) == 0 and humanoid.Health == 0)
                        _G.order ..= "D"
                        _G.deaths += 1
                    end)
                end)
            end)
        "#.into(),
        ..default()
    });
    let hazard = app.world_mut().spawn((Name::new("Hazard"), CollidingEntities::default())).id();
    app.world_mut().spawn((
        ChildOf(hazard),
        ServerScript {
            code: r#"
                script.Parent.Touched:Connect(function(hit)
                    assert(hit:IsA("BasePart"))
                    local humanoid = hit.Parent:FindFirstChildOfClass("Humanoid")
                    local protection = Instance.new("ForceField")
                    protection.Parent = hit.Parent
                    humanoid:TakeDamage(1000)
                    assert(humanoid.Health == 100)
                    humanoid.Health = 80
                    protection:Destroy()
                    humanoid.MaxHealth = 50
                    humanoid:TakeDamage(20)
                    humanoid:TakeDamage(-5)
                    humanoid:TakeDamage(35)
                    humanoid:TakeDamage(35)
                    humanoid.Health = 50
                    assert(humanoid.Health == 0)
                end)
            "#.into(),
            ..default()
        },
    ));
    app.update();
    let player = app.world_mut().spawn((Player::default(), PlayerLife::default(), HealthChanges::default())).id();
    app.update();
    assert_eq!(server_global::<String>(&app, "order"), "PC");
    app.world_mut().get_mut::<CollidingEntities>(hazard).unwrap().0.insert(player);
    app.update();
    assert_eq!(server_global::<Vec<f32>>(&app, "health_events"), vec![80.0, 50.0, 30.0, 35.0, 0.0]);
    assert_eq!(server_global::<String>(&app, "order"), "PCSD");
    assert_eq!(server_global::<i32>(&app, "deaths"), 1);
    app.world_mut().get_mut::<PlayerLife>(player).unwrap().respawn(crate::common::net::player_life::PLAYER_SPAWN_POSITION);
    app.update();
    assert_eq!(server_global::<String>(&app, "order"), "PCSDRC");
}

#[test]
fn player_life_local_scripts_observe_replicated_death_and_cannot_change_health() {
    use crate::common::net::player_life::PlayerLife;

    let mut app = script_app();
    app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
    app.world_mut().spawn((Name::new("Players"), PlayersServiceContainer));
    let player = app.world_mut().spawn((Player::default(), PlayerLife::default(), crate::client::LocalPlayer)).id();
    app.world_mut().spawn(LocalScript {
        code: r#"
            local h = game:GetService("Players").LocalPlayer.Character.Humanoid
            h.Health = 0
            h:TakeDamage(100)
            assert(h.Health == 100)
            h.HealthChanged:Connect(function(health) _G.observed_health = health end)
            h.Died:Connect(function() _G.died = h:GetState() == Enum.HumanoidStateType.Dead end)
        "#.into(),
        ..default()
    });
    app.update();
    assert_eq!(app.world().get::<PlayerLife>(player).unwrap().health(), 100.0);
    app.world_mut().get_mut::<PlayerLife>(player).unwrap().set_health(0.0);
    app.update();
    assert_eq!(client_global::<f32>(&app, "observed_health"), 0.0);
    assert!(client_global::<bool>(&app, "died"));
}

#[test]
fn server_scripts_discover_run_and_restart_on_edit() {
    let mut app = script_app();
    let entity = app
        .world_mut()
        .spawn((
            Name::new("Counter"),
            ServerScript {
                code: "_G.runs = (_G.runs or 0) + 1".to_string(),
                ..default()
            },
        ))
        .id();

    app.update();
    assert_eq!(server_global::<i32>(&app, "runs"), 1);

    app.world_mut().entity_mut(entity).insert(ServerScript {
        code: "_G.runs = (_G.runs or 0) + 2".to_string(),
        ..default()
    });
    app.update();
    assert_eq!(server_global::<i32>(&app, "runs"), 3);

    app.update();
    assert_eq!(server_global::<i32>(&app, "runs"), 3);
}

#[test]
fn disabled_scripts_do_not_run() {
    let mut app = script_app();
    app.world_mut().spawn((
        Name::new("Off"),
        ServerScript {
            code: "_G.should_not_run = true".to_string(),
            enabled: false,
            ..default()
        },
    ));

    app.update();
    let value = server_global::<LuaValue>(&app, "should_not_run");
    assert_eq!(value, LuaValue::Nil);
}

#[test]
fn local_scripts_run_on_the_client_vm() {
    let mut app = script_app();
    app.world_mut().spawn((
        Name::new("L"),
        LocalScript {
            code: "_G.client_ran = true".to_string(),
            ..default()
        },
        lightyear::prelude::Replicate::default(),
    ));

    app.update();
    assert!(client_global::<bool>(&app, "client_ran"));
    let value = server_global::<LuaValue>(&app, "client_ran");
    assert_eq!(value, LuaValue::Nil);
}

#[test]
fn scripts_error_without_crashing_the_engine() {
    let mut app = script_app();
    app.world_mut().spawn((
        Name::new("Bad"),
        ServerScript {
            code: "error('script exploded')".to_string(),
            ..default()
        },
    ));
    app.update();
    app.world_mut().spawn((
        Name::new("Good"),
        ServerScript {
            code: "_G.good_ran = true".to_string(),
            ..default()
        },
    ));
    app.update();
    assert!(server_global::<bool>(&app, "good_ran"));
}

#[test]
fn player_added_fires_for_joining_players() {
    let mut app = script_app();
    app.world_mut()
        .spawn((Name::new("Players"), PlayersServiceContainer));
    app.world_mut().spawn((
        Name::new("Connector"),
        ServerScript {
            code: r#"
                    Players.PlayerAdded:Connect(function(p)
                        _G.added = (_G.added or 0) + 1
                        _G.last_added = p.Name
                    end)
                "#
            .to_string(),
            ..default()
        },
    ));

    app.update();
    assert_eq!(server_global::<LuaValue>(&app, "added"), LuaValue::Nil);

    app.world_mut().spawn((
        Name::new("Bob"),
        Player {
            client_id: 1,
            ..default()
        },
    ));
    app.update();
    assert_eq!(server_global::<i32>(&app, "added"), 1);
    assert_eq!(server_global::<String>(&app, "last_added"), "Bob");

    app.update();
    assert_eq!(server_global::<i32>(&app, "added"), 1);
}

#[test]
fn touched_fires_once_per_contact() {
    let mut app = script_app();
    app.world_mut().spawn((
        Name::new("Sensor"),
        ServerScript {
            code: r#"
                    _G.p = Instance.new("Part")
                    _G.count = 0
                    _G.p.Touched:Connect(function()
                        _G.count = _G.count + 1
                    end)
                "#
            .to_string(),
            ..default()
        },
    ));
    app.update();

    let part = {
        let ud: mlua::AnyUserData = server_global(&app, "p");
        ud.borrow::<crate::scripting::userdata::instance::Instance>()
            .unwrap()
            .entity
    };
    let other = app.world_mut().spawn(Name::new("Other")).id();

    app.world_mut().entity_mut(part).insert(CollidingEntities(
        bevy::ecs::entity::EntityHashSet::from([other]),
    ));
    app.update();
    assert_eq!(server_global::<i32>(&app, "count"), 1);

    app.update();
    assert_eq!(server_global::<i32>(&app, "count"), 1);

    app.world_mut().entity_mut(part).insert(CollidingEntities(
        bevy::ecs::entity::EntityHashSet::from([other]),
    ));
    app.update();
    assert_eq!(server_global::<i32>(&app, "count"), 1);

    app.world_mut()
        .entity_mut(part)
        .remove::<CollidingEntities>();
    app.update();

    app.world_mut().entity_mut(part).insert(CollidingEntities(
        bevy::ecs::entity::EntityHashSet::from([other]),
    ));
    app.update();
    assert_eq!(server_global::<i32>(&app, "count"), 2);
}

#[test]
fn run_service_events_fire_every_frame() {
    let mut app = script_app();
    app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
    app.world_mut().spawn((
        Name::new("Connector"),
        ServerScript {
            code: r#"
                    RunService.Heartbeat:Connect(function(dt)
                        _G.hb = (_G.hb or 0) + 1
                        _G.last_dt = dt
                    end)
                    RunService.Stepped:Connect(function(time, dt)
                        _G.stepped = (_G.stepped or 0) + 1
                        _G.step_delta = dt
                    end)
                "#
            .to_string(),
            ..default()
        },
    ));

    app.update();
    assert_eq!(server_global::<i32>(&app, "hb"), 1);
    assert_eq!(server_global::<i32>(&app, "stepped"), 1);
    let dt: f64 = server_global(&app, "last_dt");
    assert!(dt >= 0.0, "Heartbeat must pass the frame delta");
    assert_eq!(server_global::<f64>(&app, "step_delta"), dt);

    app.update();
    assert_eq!(server_global::<i32>(&app, "hb"), 2);
}

#[test]
fn stale_connections_swept_end_to_end() {
    let mut app = script_app();
    app.world_mut().spawn((
        Name::new("Sensor"),
        ServerScript {
            code: r#"
                    _G.p = Instance.new("Part")
                    _G.p.Touched:Connect(function() end)
                "#
            .to_string(),
            ..default()
        },
    ));
    app.update();

    let part = {
        let ud: mlua::AnyUserData = server_global(&app, "p");
        ud.borrow::<crate::scripting::userdata::instance::Instance>()
            .unwrap()
            .entity
    };
    assert!(
        app.world()
            .resource::<ServerScriptVM>()
            .registry
            .lock()
            .unwrap()
            .connections
            .contains_key(&(part, "Touched"))
    );

    app.world_mut().entity_mut(part).despawn();
    app.update();
    assert!(
        !app.world()
            .resource::<ServerScriptVM>()
            .registry
            .lock()
            .unwrap()
            .connections
            .contains_key(&(part, "Touched"))
    );
}
