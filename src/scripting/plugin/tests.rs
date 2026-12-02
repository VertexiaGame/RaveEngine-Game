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
    let workspace = app.world_mut().spawn(Name::new("Workspace")).id();
    let players = app.world_mut().spawn(Name::new("Players")).id();
    let lighting = app.world_mut().spawn(Name::new("Lighting")).id();

    app.update();

    let cache = app.world().resource::<ServiceEntities>();
    assert_eq!(cache.workspace, Some(workspace));
    assert_eq!(cache.players, Some(players));
    assert_eq!(cache.lighting, Some(lighting));
}

#[test]
fn refreshes_renamed_and_recreated_services() {
    let mut app = cache_app();
    let old_workspace = app.world_mut().spawn(Name::new("Workspace")).id();
    let old_players = app.world_mut().spawn(Name::new("Players")).id();
    app.world_mut().spawn(Name::new("Lighting"));
    app.update();

    app.world_mut()
        .entity_mut(old_workspace)
        .insert(Name::new("Renamed"));
    app.world_mut().despawn(old_players);
    let workspace = app.world_mut().spawn(Name::new("Workspace")).id();
    let players = app.world_mut().spawn(Name::new("Players")).id();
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
    app.world_mut().spawn(Name::new("Workspace"));
    app.world_mut().spawn((
        Name::new("Connector"),
        ServerScript {
            code: r#"
                    RunService.Heartbeat:Connect(function(dt)
                        _G.hb = (_G.hb or 0) + 1
                        _G.last_dt = dt
                    end)
                    RunService.Stepped:Connect(function(dt)
                        _G.stepped = (_G.stepped or 0) + 1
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
