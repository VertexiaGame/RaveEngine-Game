use crate::scripting::ecs::ModuleScript;
use crate::scripting::userdata::instance::Instance;
use crate::scripting::vm::{
    compiler::compile_script,
    sandbox::{current_caller_frame, set_caller_frame},
    server_vm::WorldRef,
};
use bevy::prelude::*;
use mlua::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

pub struct ModuleCache {
    pub cached_results: HashMap<Entity, LuaValue>,
    pub loading_modules: HashSet<Entity>,
}

pub struct ModuleCacheRef(pub Arc<Mutex<ModuleCache>>);

pub fn register_require(lua: &Lua) -> LuaResult<()> {
    let require = lua.create_function(|lua, value: LuaValue| {
        let expected = || LuaError::runtime("require expects a ModuleScript instance");
        let LuaValue::UserData(value) = value else {
            return Err(expected());
        };
        let instance = *value.borrow::<Instance>().map_err(|_| expected())?;

        let world_ref = lua
            .app_data_ref::<WorldRef>()
            .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
        let world = unsafe { &*world_ref.0 };
        let module = world
            .get::<ModuleScript>(instance.entity)
            .ok_or_else(|| LuaError::runtime("Provided Instance is not a ModuleScript"))?;
        let cache = lua.app_data_ref::<ModuleCacheRef>().unwrap();
        {
            let mut cache = cache.0.lock().unwrap();
            if let Some(result) = cache.cached_results.get(&instance.entity) {
                return Ok(result.clone());
            }
            if !cache.loading_modules.insert(instance.entity) {
                return Err(LuaError::runtime(
                    "Cyclic require dependency detected for ModuleScript",
                ));
            }
        }

        // Copy the source before running Luau, which can mutate or destroy the instance.
        let code = module.code.clone();
        let name = format!("ModuleScript[{}]", instance.entity);
        let result = compile_script(lua, &code, &name, instance).and_then(|function| {
            let (caller, line) = current_caller_frame(lua);
            set_caller_frame(lua, name, None);
            let result = function.call::<LuaMultiValue>(());
            set_caller_frame(lua, caller, line);
            let mut values = result?;
            if values.len() != 1 {
                return Err(LuaError::runtime(
                    "ModuleScript must return exactly one value",
                ));
            }
            Ok(values.pop_front().unwrap())
        });

        let mut cache = cache.0.lock().unwrap();
        cache.loading_modules.remove(&instance.entity);
        if let Ok(value) = &result {
            cache.cached_results.insert(instance.entity, value.clone());
        }
        result
    })?;
    lua.globals().set("require", require)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripting::testing::{eval, test_vm, test_world};
    use crate::scripting::userdata::instance::Instance;

    fn spawn_module(world: &mut World, name: &str, code: &str) -> Entity {
        world
            .spawn((
                Name::new(name.to_string()),
                crate::scripting::ecs::ModuleScript {
                    code: code.to_string(),
                },
            ))
            .id()
    }

    fn require_of(
        vm: &crate::scripting::vm::server_vm::ServerScriptVM,
        entity: Entity,
    ) -> mlua::Result<LuaValue> {
        let require: LuaFunction = vm.lua.globals().get("require").unwrap();
        let inst = vm.lua.create_userdata(Instance { entity }).unwrap();
        require.call(inst)
    }

    #[test]
    fn module_results_are_cached() {
        let mut world = test_world();
        let module = spawn_module(
            &mut world,
            "M",
            "_G.runs = (_G.runs or 0) + 1 return { value = 42 }",
        );
        let vm = test_vm(&mut world);

        let inst = vm.lua.create_userdata(Instance { entity: module }).unwrap();
        let require: LuaFunction = vm.lua.globals().get("require").unwrap();
        require.call::<()>(inst.clone()).unwrap();
        require.call::<()>(inst.clone()).unwrap();

        assert_eq!(vm.lua.globals().get::<i32>("runs").unwrap(), 1);
        vm.lua.globals().set("m", inst).unwrap();
        let same: bool = eval(&vm, "return require(m) == require(m)");
        assert!(same);
    }

    #[test]
    fn require_enforces_a_single_return_value() {
        let mut world = test_world();
        let cases =
            ["return", "return 1, 2", "return nil"].map(|code| spawn_module(&mut world, "M", code));
        let vm = test_vm(&mut world);
        for module in &cases[..2] {
            let error = require_of(&vm, *module).unwrap_err();
            assert!(error.to_string().contains("exactly one value"));
        }
        assert_eq!(require_of(&vm, cases[2]).unwrap(), LuaValue::Nil);
    }

    #[test]
    fn require_rejects_non_module_instances() {
        let mut world = test_world();
        let part = crate::scripting::testing::spawn_brick(&mut world, "Part");
        let vm = test_vm(&mut world);

        let err = require_of(&vm, part).unwrap_err();
        assert!(err.to_string().contains("not a ModuleScript"), "got: {err}");
    }

    #[test]
    fn require_rejects_non_instance_values() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        let ok: bool = eval(&vm, "return pcall(require, 123)");
        assert!(!ok);
    }

    #[test]
    fn failed_modules_are_not_cached_and_can_be_retried() {
        let mut world = test_world();
        let module = spawn_module(&mut world, "M", "error('first attempt fails')");
        let vm = test_vm(&mut world);

        assert!(require_of(&vm, module).is_err());

        world
            .entity_mut(module)
            .insert(crate::scripting::ecs::ModuleScript {
                code: "return 'fixed'".to_string(),
            });
        let res = require_of(&vm, module).unwrap();
        assert_eq!(
            res,
            LuaValue::String(vm.lua.create_string("fixed").unwrap())
        );
    }

    #[test]
    fn module_environments_are_isolated() {
        let mut world = test_world();
        let module = spawn_module(&mut world, "M", "module_side_effect = true return 'ok'");
        let vm = test_vm(&mut world);

        require_of(&vm, module).unwrap();

        assert_eq!(
            vm.lua
                .globals()
                .get::<LuaValue>("module_side_effect")
                .unwrap(),
            LuaValue::Nil
        );
    }

    #[test]
    fn module_sees_globals_through_environment() {
        let mut world = test_world();
        let module = spawn_module(&mut world, "M", "return task ~= nil and Vector3 ~= nil");
        let vm = test_vm(&mut world);
        let res = require_of(&vm, module).unwrap();
        assert_eq!(res, LuaValue::Boolean(true));
    }

    #[test]
    fn cyclic_require_is_rejected() {
        let mut world = test_world();
        let folder = world.spawn(Name::new("F")).id();
        let a = spawn_module(
            &mut world,
            "A",
            "return require(script.Parent:FindFirstChild('B'))",
        );
        let b = spawn_module(
            &mut world,
            "B",
            "return require(script.Parent:FindFirstChild('A'))",
        );
        world.entity_mut(folder).add_child(a);
        world.entity_mut(folder).add_child(b);

        let vm = test_vm(&mut world);
        let err = require_of(&vm, a).unwrap_err();
        assert!(err.to_string().contains("Cyclic require"), "got: {err}");
    }
}
