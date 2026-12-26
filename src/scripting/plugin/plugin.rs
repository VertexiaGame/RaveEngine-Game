use super::collisions::*;
use super::lifecycle::*;
use super::players::*;
use super::services::*;
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use crate::scripting::vm::client_vm::ClientScriptVM;
use crate::scripting::vm::scheduler::{
    LuaScheduler, LuaTask, PreviousCollisions, ServiceEntities, yielded_to_wake,
};
use crate::scripting::vm::server_vm::{ServerScriptVM, WorldRef};
use avian3d::prelude::CollidingEntities;
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::{Arc, Mutex};

pub struct ScriptingPlugin;

impl Plugin for ScriptingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ServiceEntities>()
            .init_resource::<crate::scripting::userdata::raycast::RaycastQuery>()
            .init_resource::<PreviousCollisions>()
            .init_resource::<crate::client::tool_scripts::ClientToolScripts>()
            .register_type::<ServerScript>()
            .register_type::<LocalScript>()
            .register_type::<ModuleScript>()
            .add_systems(
                Update,
                (
                    super::player_life::prepare_characters,
                    discover_and_run_server_scripts,
                    crate::client::tool_scripts::sync_tool_scripts,
                    discover_and_run_local_scripts,
                    crate::client::tool_scripts::dispatch_equip_events,
                    detect_player_added_events,
                    super::player_life::dispatch_character_added,
                    detect_touched_collisions,
                    super::player_life::dispatch_health_signals,
                    trigger_run_service_events,
                )
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                (cache_service_entities, sweep_stale_connections),
            )
            .add_systems(
                FixedPostUpdate,
                super::detectors::apply_drag_forces.in_set(avian3d::prelude::PhysicsSystems::Prepare),
            );
    }
}
