use crate::scripting::vm::sandbox::{MAX_PENDING_TASKS, current_caller_frame, current_script_owner};
use crate::scripting::vm::scheduler::{LuaTask, SchedulerRef, duration_to_wake, yielded_to_wake};
use bevy::prelude::*;
use mlua::prelude::*;
use std::time::Instant;

pub fn register_task(lua: &Lua) -> mlua::Result<()> {
    let task_table = lua.create_table()?;
    let origin = Instant::now();
    let clock = lua.create_function(move |_, ()| Ok(origin.elapsed().as_secs_f64()))?;
    let wait_fn: LuaFunction = lua
        .load(
            r#"function(clock, yield)
            return function(seconds)
                assert(seconds == nil or type(seconds) == "number", "task.wait expects a duration")
                local start = clock()
                yield(seconds or 0)
                return clock() - start
            end
        end"#,
        )
        .eval::<LuaFunction>()?
        .call((
            clock,
            lua.globals()
                .get::<LuaTable>("coroutine")?
                .get::<LuaFunction>("yield")?,
        ))?;
    task_table.set("wait", wait_fn.clone())?;
    let spawn_fn = lua.create_function(|lua, (val, args): (LuaValue, LuaMultiValue)| {
        let thread = match val {
            LuaValue::Function(f) => lua.create_thread(f)?,
            LuaValue::Thread(t) => t,
            _ => {
                return Err(mlua::Error::RuntimeError(
                    "task.spawn expects function or thread".to_string(),
                ));
            }
        };
        let (source, _) = current_caller_frame(lua);
        let owner = current_script_owner(lua);
        let scheduler_ref = lua.app_data_ref::<SchedulerRef>().unwrap();
        {
            let mut scheduler = scheduler_ref.0.lock().unwrap();
            check_capacity(&scheduler)?;
            scheduler.in_flight += 1;
        }
        // Nested resumes share the caller's execution and entity budgets.
        let result = thread.resume::<LuaValue>(args);
        let mut scheduler = scheduler_ref.0.lock().unwrap();
        scheduler.in_flight -= 1;
        match result {
            Ok(yielded) => {
                if thread.status() == LuaThreadStatus::Resumable {
                    let key = lua.create_registry_value(thread.clone())?;
                    scheduler.tasks.push(LuaTask {
                        thread_key: key,
                        wake_time: yielded_to_wake(yielded, std::time::Instant::now()),
                        callback_key: None,
                        source,
                        owner,
                    });
                }
            }
            Err(e) => {
                error!("Luau task.spawn error: {}", e);
                crate::scripting::output::push_error("task.spawn", e.to_string());
            }
        }
        Ok(thread)
    })?;
    task_table.set("spawn", spawn_fn.clone())?;
    let defer_fn = lua.create_function(|lua, f: LuaFunction| {
        let (source, _) = current_caller_frame(lua);
        let scheduler_ref = lua.app_data_ref::<SchedulerRef>().unwrap();
        let mut scheduler = scheduler_ref.0.lock().unwrap();
        check_capacity(&scheduler)?;
        let thread = lua.create_thread(f)?;
        let key = lua.create_registry_value(thread.clone())?;
        scheduler.deferred.push_back(LuaTask {
            thread_key: key,
            wake_time: None,
            callback_key: None,
            source,
            owner: current_script_owner(lua),
        });
        Ok(thread)
    })?;
    let wrap_defer: LuaFunction = lua
        .load(
            r#"function(defer)
        return function(f, ...)
            assert(type(f) == "function", "task.defer expects a function")
            local args = table.pack(...)
            return defer(function() f(table.unpack(args, 1, args.n)) end)
        end
    end"#,
        )
        .eval()?;
    task_table.set("defer", wrap_defer.call::<LuaFunction>(defer_fn)?)?;
    let delay_fn = lua.create_function(|lua, (seconds, f): (f64, LuaFunction)| {
        let wake_time = duration_to_wake(seconds, std::time::Instant::now()).ok_or_else(|| {
            mlua::Error::RuntimeError(
                "task.delay expects a finite, non-negative duration in range".to_string(),
            )
        })?;
        let (source, _) = current_caller_frame(lua);
        let scheduler_ref = lua.app_data_ref::<SchedulerRef>().unwrap();
        let mut scheduler = scheduler_ref.0.lock().unwrap();
        check_capacity(&scheduler)?;
        let thread = lua.create_thread(f)?;
        let key = lua.create_registry_value(thread.clone())?;
        scheduler.tasks.push(LuaTask {
            thread_key: key,
            wake_time: Some(wake_time),
            callback_key: None,
            source,
            owner: current_script_owner(lua),
        });
        Ok(thread)
    })?;
    let wrap_delay: LuaFunction = lua
        .load(
            r#"function(delay)
        return function(seconds, f, ...)
            assert(type(f) == "function", "task.delay expects a function")
            local args = table.pack(...)
            return delay(seconds, function() f(table.unpack(args, 1, args.n)) end)
        end
    end"#,
        )
        .eval()?;
    task_table.set("delay", wrap_delay.call::<LuaFunction>(delay_fn)?)?;
    lua.globals().set("task", task_table)?;
    lua.globals().set("wait", wait_fn)?;
    lua.globals().set("spawn", spawn_fn)?;
    let delay_global: LuaFunction = lua
        .load("function(seconds, f, ...) return task.delay(seconds, f, ...) end")
        .eval()?;
    lua.globals().set("delay", delay_global)?;
    Ok(())
}

fn check_capacity(scheduler: &crate::scripting::vm::scheduler::LuaScheduler) -> LuaResult<()> {
    if scheduler.has_capacity() {
        return Ok(());
    }
    Err(LuaError::runtime(format!(
        "too many pending tasks (limit {MAX_PENDING_TASKS})"
    )))
}
