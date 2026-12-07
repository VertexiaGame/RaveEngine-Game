use super::scheduler::{LuaScheduler, ScriptRegistry};
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::{Arc, Mutex};

#[derive(Resource)]
pub struct ClientScriptVM {
    pub lua: Lua,
    pub scheduler: Arc<Mutex<LuaScheduler>>,
    pub registry: Arc<Mutex<ScriptRegistry>>,
}

impl ClientScriptVM {
    pub fn new() -> Self {
        let vm = crate::scripting::vm::create_vm();
        vm.lua.set_app_data(crate::scripting::userdata::instance::player_life::ClientHealthView);
        Self {
            lua: vm.lua,
            scheduler: vm.scheduler,
            registry: vm.registry,
        }
    }
}
