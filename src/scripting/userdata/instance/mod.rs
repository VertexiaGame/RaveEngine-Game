pub mod core;
pub(crate) mod cloning;
pub mod events;
pub mod hierarchy;
pub(crate) mod player_life;
pub mod properties;
pub mod signals;
mod spawn_location;
pub use core::{Instance, class_name_of, find_service_entity};
pub use signals::RBXScriptSignal;
use avian3d::prelude::*;
use bevy::prelude::*;
use mlua::prelude::*;
use crate::common::game::bricks::components::{Brick, BrickPhysics};
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};

pub(crate) fn register_members<T: LuaUserData>(
    fields: &mut impl LuaUserDataFields<T>,
    extra_fields: &'static [&'static str],
    extra_methods: &'static [&'static str],
) {
    super::members::register(
        fields,
        [properties::INSTANCE_FIELDS, hierarchy::FIELDS, extra_fields],
        [hierarchy::METHODS, extra_methods],
    );
}

impl LuaUserData for Instance {
    super::members::instance_members!(&[], &[]);

    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(LuaMetaMethod::Eq, |_, this, other: LuaAnyUserData| {
            if let Ok(other_inst) = other.borrow::<Instance>() {
                Ok(this.entity == other_inst.entity)
            } else {
                Ok(false)
            }
        });

        methods.add_meta_method(LuaMetaMethod::ToString, |lua, this, _: ()| {
            let world_ref = lua
                .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                .unwrap();
            let world = unsafe { &*world_ref.0 };
            let name = world
                .get::<Name>(this.entity)
                .map(|n| n.as_str().to_string())
                .unwrap_or_else(|| "Instance".to_string());
            Ok(name)
        });

        methods.add_meta_method(LuaMetaMethod::Index, |lua, this, key: mlua::LuaString| {
            let world_ref = lua
                .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                .unwrap();
            let world = unsafe { &mut *world_ref.0 };

            if world.get_entity(this.entity).is_err() && key.to_str()?.as_ref() != hierarchy::DESTROY {
                return Err(mlua::Error::RuntimeError(
                    "Instance has been destroyed".to_string(),
                ));
            }

            let key_str = key.to_str()?;
            let key_ref: &str = key_str.as_ref();
            if let Some(res) = player_life::get(lua, world, this.entity, key_ref) {
                return res;
            }
            if let Some(res) = spawn_location::get(lua, world, this.entity, key_ref) {
                return res;
            }
            if let Some(res) = properties::try_get_property(lua, this, world, key_ref) {
                return res;
            }
            if let Some(res) = hierarchy::try_get_hierarchy(lua, this, world, key_ref) {
                return res;
            }
            if let Some(res) = events::try_get_event(lua, this, world, key_ref) {
                return res;
            }
            if let Some(res) = core::try_get_service(lua, world, key_ref) {
                return res;
            }
            if world.get::<crate::common::game::tools::Tool>(this.entity).is_some()
                || world.get::<crate::common::game::tools::Backpack>(this.entity).is_some()
                || world.get::<crate::common::game::tools::StarterPack>(this.entity).is_some()
                || world.get::<crate::common::net::components::Player>(this.entity).is_some()
                || world.get::<crate::scripting::plugin::player_life::CharacterModel>(this.entity).is_some()
            {
                if let Some(entity) = world.get::<Children>(this.entity).into_iter().flat_map(Children::iter)
                    .find(|&entity| world.get::<Name>(entity).is_some_and(|name| name.as_str() == key_ref))
                {
                    return lua.create_userdata(Instance { entity }).map(LuaValue::UserData);
                }
            }
            Ok(LuaValue::Nil)
        });

        methods.add_meta_method(LuaMetaMethod::NewIndex, |lua, this, (key, value): (mlua::LuaString, LuaValue)| {
            let world_ref = lua.app_data_ref::<crate::scripting::vm::server_vm::WorldRef>().unwrap();
            let world = unsafe { &mut *world_ref.0 };

            if world.get_entity(this.entity).is_err() {
                return Err(mlua::Error::RuntimeError("Instance has been destroyed".to_string()));
            }

            let key_str = key.to_str()?;
            let key_ref: &str = key_str.as_ref();
            if let Some(res) = player_life::set(lua, world, this.entity, key_ref, &value) {
                return res;
            }
            if let Some(res) = spawn_location::set(lua, world, this.entity, key_ref, &value) {
                return res;
            }
            if key_ref == hierarchy::PARENT {
                let parent = hierarchy::resolve_parent(world, &value)?;
                return hierarchy::set_parent(world, this.entity, parent);
            }
            if let Some(res) = properties::try_set_property(lua, this, world, key_ref, value) {
                return res;
            }
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::net::components::{
        LightingServiceContainer, Player, PlayersServiceContainer,
    };
    use crate::scripting::testing::{
        advance, entity_of, eval, global, run_script, spawn_brick, test_vm, test_world,
    };

    #[test]
    fn starter_pack_is_a_live_service_with_scriptable_tools() {
        let mut world = test_world();
        crate::common::game::tools::StarterPack::spawn(&mut world.commands());
        world.flush();
        let vm = test_vm(&mut world);
        assert!(eval::<bool>(&vm, r#"
            local pack = game:GetService("StarterPack")
            assert(pack == game.StarterPack and pack == StarterPack)
            local tool = Instance.new("Tool", pack)
            local handle = Instance.new("Part", tool)
            handle.Name = "Handle"
            tool.Grip = CFrame.new(1, 2, 3)
            tool.Enabled = false
            assert(tool:IsA("Tool") and tool.Parent == pack and pack.Tool == tool)
            assert(tool.Handle == handle and not tool.Enabled and tool.Grip.Position.X == 1)
            assert(not pcall(function() pack:Destroy() end))
            tool:Destroy()
            return #pack:GetChildren() == 0
        "#));
    }

    #[test]
    fn spawn_location_luau_inherits_part_and_exposes_settings_and_respawn_override() {
        let mut world = test_world();
        world.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
        let player = world.spawn(Player::default()).id();
        let vm = test_vm(&mut world);
        expose(&vm, "player", player);
        run_script(&vm, r#"
            local spawn = Instance.new("SpawnLocation")
            assert(spawn:IsA("SpawnLocation") and spawn:IsA("Part") and spawn:IsA("BasePart"))
            assert(spawn.Parent == nil and spawn.Enabled)
            assert(workspace:FindFirstChild("SpawnLocation") == nil)
            spawn.Parent = workspace
            assert(spawn.Parent == workspace)
            spawn.Enabled = false
            assert(workspace:FindFirstChild("SpawnLocation") == spawn and not spawn.Enabled)
            assert(spawn.TeamColor == nil and spawn.Duration == nil)
            player.RespawnLocation = spawn
            assert(player.RespawnLocation == spawn)
            local clone = spawn:Clone()
            assert(clone.Parent == nil and not clone.Enabled)
            player.RespawnLocation = nil
            assert(player.RespawnLocation == nil)
            _G.done = true
        "#);
        assert!(global::<bool>(&vm, "done"));
    }

    fn expose(vm: &crate::scripting::vm::server_vm::ServerScriptVM, name: &str, entity: Entity) {
        vm.lua
            .globals()
            .set(name, vm.lua.create_userdata(Instance { entity }).unwrap())
            .unwrap();
    }

    fn count_connections(
        vm: &crate::scripting::vm::server_vm::ServerScriptVM,
        entity: Entity,
        name: &'static str,
    ) -> usize {
        vm.registry
            .lock()
            .unwrap()
            .connections
            .get(&(entity, name))
            .map_or(0, |conns| conns.len())
    }

    #[test]
    fn class_names_cover_all_known_entity_kinds() {
        let mut world = test_world();
        let vm = test_vm(&mut world);

        let workspace = world.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot)).id();
        let players = world.spawn(PlayersServiceContainer).id();
        let lighting = world.spawn(LightingServiceContainer).id();
        let asset_service = world
            .spawn(crate::common::net::components::AssetServiceContainer)
            .id();
        let player = world.spawn(Player::default()).id();
        let brick = spawn_brick(&mut world, "Brick");
        let server_script = world.spawn((Name::new("S"), ServerScript::default())).id();
        let local_script = world.spawn((Name::new("L"), LocalScript::default())).id();
        let module = world.spawn((Name::new("M"), ModuleScript::default())).id();
        let image = world
            .spawn((
                Name::new("Image"),
                crate::common::game::assets::components::Image::default(),
            ))
            .id();
        let folder = world.spawn(Name::new("Folder")).id();

        let cases = [
            (workspace, "Workspace"),
            (players, "Players"),
            (lighting, "Lighting"),
            (asset_service, "AssetService"),
            (player, "Player"),
            (brick, "Part"),
            (server_script, "Script"),
            (local_script, "LocalScript"),
            (module, "ModuleScript"),
            (image, "Image"),
            (folder, "Folder"),
        ];
        for (i, (entity, expected)) in cases.into_iter().enumerate() {
            expose(&vm, "e", entity);
            let class: String = eval(&vm, "return e.ClassName");
            assert_eq!(class, expected, "entity #{i}");
        }
    }

    #[test]
    fn index_unknown_keys_return_nil() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        let entity = spawn_brick(&mut world, "Brick");
        expose(&vm, "e", entity);
        let is_nil: bool = eval(&vm, "return e.NotARealProperty == nil");
        assert!(is_nil);
    }

    #[test]
    fn instance_equality_and_tostring() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        let entity = spawn_brick(&mut world, "MyBrick");
        expose(&vm, "e", entity);
        expose(&vm, "f", entity);
        let other = spawn_brick(&mut world, "Other");
        expose(&vm, "g", other);

        let (eq, ne, str): (bool, bool, String) = eval(&vm, "return e == f, e == g, tostring(e)");
        assert!(eq);
        assert!(!ne);
        assert_eq!(str, "MyBrick");
    }

    #[test]
    fn part_properties_round_trip_through_lua() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            local p = Instance.new("Part")
            p.Name = "Hello"
            p.CFrame = CFrame.new(5, 6, 7) * CFrame.angles(0, math.pi / 2, 0)
            p.Position = Vector3.new(10, 20, 30)
            p.Size = Vector3.new(2, 3, 4)
            p.Color = Color3.fromRGB(255, 0, 0)
            p.Anchored = false
            p.CanCollide = false
            _G.part = p
        "#,
        );
        let part = entity_of(&vm, "part");

        let (name, class, px, py, pz, sx, sz, look_x, look_z, r, g, b, anchored, can_collide): (
            String,
            String,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            f64,
            bool,
            bool,
        ) = eval(
            &vm,
            r#"
                local p = _G.part
                local cf = p.CFrame
                return p.Name, p.ClassName,
                       p.Position.X, p.Position.Y, p.Position.Z,
                       p.Size.X, p.Size.Z,
                       cf.LookVector.X, cf.LookVector.Z,
                       p.Color.R, p.Color.G, p.Color.B,
                       p.Anchored, p.CanCollide
            "#,
        );
        assert_eq!(name, "Hello");
        assert_eq!(class, "Part");
        assert_eq!((px, py, pz), (10.0, 20.0, 30.0));
        assert!((sx - 2.0).abs() < 1e-4 && (sz - 4.0).abs() < 1e-4);
        assert!(look_x.abs() > 0.999, "look_x: {look_x}");
        assert!(look_z.abs() < 1e-3);
        assert!((r - 1.0).abs() < 0.01);
        assert!(g.abs() < 0.01);
        assert!(b.abs() < 0.01);
        assert!(!anchored);
        assert!(!can_collide);

        let phys = world.get::<BrickPhysics>(part).unwrap();
        assert!(phys.enabled, "Anchored=false must enable physics");
        assert!(!phys.player_can_collide);
        assert_eq!(
            world.get::<RigidBody>(part).unwrap(),
            &RigidBody::Dynamic,
            "unanchored parts must become dynamic"
        );
    }

    #[test]
    fn anchoring_a_part_makes_it_static() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            local p = Instance.new("Part")
            p.Anchored = true
            _G.part = p
        "#,
        );
        let part = entity_of(&vm, "part");
        assert!(world.get::<BrickPhysics>(part).unwrap().enabled == false);
        assert_eq!(world.get::<RigidBody>(part).unwrap(), &RigidBody::Static);
        let anchored: bool = eval(&vm, "return _G.part.Anchored");
        assert!(anchored);
    }

    #[test]
    fn sound_properties_round_trip_through_lua() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            local s = Instance.new("Sound")
            s.ID = "sound/77"
            s.Volume = 80
            s.Speed = 1.5
            s.Looped = true
            s.ReplicateTimeToClients = true
            s.Spatial = true
            s:Play()
            _G.sound = s
        "#,
        );
        let sound_entity = entity_of(&vm, "sound");
        let sound = world
            .get::<crate::common::game::assets::components::Sound>(sound_entity)
            .expect("sound instance should carry a Sound component");
        assert_eq!(sound.asset_id, 77);
        assert!((sound.volume - 80.0).abs() < 1e-4);
        assert!((sound.speed - 1.5).abs() < 1e-4);
        assert!(sound.looped);
        assert!(sound.replicate_time);
        assert!(sound.playing, "Play() must set Playing");
        assert!(sound.spatial);

        let (id, class, volume, speed, looped, replicate, playing, spatial): (
            String,
            String,
            f64,
            f64,
            bool,
            bool,
            bool,
            bool,
        ) = eval(
            &vm,
            "return _G.sound.ID, _G.sound.ClassName, _G.sound.Volume, _G.sound.Speed, _G.sound.Looped, _G.sound.ReplicateTimeToClients, _G.sound.Playing, _G.sound.Spatial",
        );
        assert_eq!(id, "sound/77");
        assert_eq!(class, "Sound");
        assert!((volume - 80.0).abs() < 1e-4);
        assert!((speed - 1.5).abs() < 1e-4);
        assert!(looped && replicate && playing && spatial);

        run_script(&vm, "_G.sound:Stop()");
        let playing_after: bool = eval(&vm, "return _G.sound.Playing");
        assert!(!playing_after);

        run_script(
            &vm,
            r#"
            _G.sound.Volume = 500
            _G.sound.Speed = -3
            _G.sound.ID = 78
        "#,
        );
        let sound = world
            .get::<crate::common::game::assets::components::Sound>(sound_entity)
            .unwrap();
        assert!((sound.volume - 100.0).abs() < 1e-4);
        assert!(
            (sound.speed
                - crate::common::game::assets::components::Sound::MIN_SPEED)
                .abs()
                < 1e-4
        );
        assert_eq!(sound.asset_id, 78);

        assert!(!sound.playing);
    }

    #[test]
    fn velocity_and_player_stats_round_trip() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        let player = world
            .spawn((Player {
                client_id: 1,
                speed: 100.0,
                jump_power: 40.0,
                username: "Tester".to_string(),
                ..default()
            },))
            .id();
        expose(&vm, "p", player);

        run_script(
            &vm,
            r#"
            local p = _G.p
            p.Velocity = Vector3.new(1, 2, 3)
            p.JumpPower = 60
            p.Speed = 120
        "#,
        );

        let (vx, vz, jp, spd): (f64, f64, f64, f64) = eval(
            &vm,
            "return _G.p.Velocity.X, _G.p.Velocity.Z, _G.p.JumpPower, _G.p.Speed",
        );
        assert_eq!((vx, vz), (1.0, 3.0));
        assert_eq!(jp, 60.0);
        assert_eq!(spd, 120.0);

        let stored = world.get::<LinearVelocity>(player).unwrap();
        assert!((stored.0.x - 0.28).abs() < 1e-6);
        let player_comp = world.get::<Player>(player).unwrap();
        assert!((player_comp.jump_power - 16.8).abs() < 1e-6);
        assert!((player_comp.speed - 33.6).abs() < 1e-6);
    }

    #[test]
    fn parent_manipulation() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.folder = Instance.new("Folder")
            _G.child = Instance.new("Folder")
            _G.child.Parent = _G.folder
        "#,
        );
        let folder = entity_of(&vm, "folder");
        let child = entity_of(&vm, "child");
        assert_eq!(world.get::<ChildOf>(child).unwrap().parent(), folder);

        run_script(&vm, "_G.child.Parent = nil");
        assert!(world.get::<ChildOf>(child).is_none());

        let gone = world.spawn(Name::new("Gone")).id();
        world.entity_mut(gone).despawn();
        expose(&vm, "gone", gone);
        let ok: bool = eval(
            &vm,
            "return pcall(function() _G.child.Parent = _G.gone end)",
        );
        assert!(!ok);
    }

    #[test]
    fn workspace_getchildren_reports_unparented_managed_entities() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        world.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
        let brick = spawn_brick(&mut world, "LooseBrick");
        world.spawn(Name::new("Ignored"));
        expose(&vm, "brick", brick);

        let found: bool = eval(
            &vm,
            r#"
                local children = workspace:GetChildren()
                for _, child in ipairs(children) do
                    if child == _G.brick then return true end
                end
                return false
            "#,
        );
        assert!(found);
    }

    #[test]
    fn children_descendants_and_findfirstchild() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            local folder = Instance.new("Folder")
            folder.Name = "F"
            local part = Instance.new("Part")
            part.Name = "Target"
            part.Parent = folder
            local script = Instance.new("Folder")
            script.Name = "Target"
            script.Parent = folder
            local sub = Instance.new("Folder")
            sub.Name = "Sub"
            sub.Parent = folder
            local deep = Instance.new("Part")
            deep.Name = "Deep"
            deep.Parent = sub
            _G.folder = folder
        "#,
        );
        let folder = entity_of(&vm, "folder");

        let (child_count, has_deep, by_name, missing, by_class): (
            usize,
            bool,
            String,
            bool,
            String,
        ) = eval(
            &vm,
            r#"
                local f = _G.folder
                local children = f:GetChildren()
                local descendants = f:GetDescendants()
                local found = f:FindFirstChild("Target")
                local deep = f:FindFirstChild("Deep", true)
                return #children, deep ~= nil,
                       found.Name, f:FindFirstChild("Nope") == nil,
                       f:FindFirstChildOfClass("Part").Name
            "#,
        );
        assert_eq!(child_count, 3);
        assert!(has_deep);
        assert_eq!(by_name, "Target");
        assert!(missing);
        assert_eq!(by_class, "Target");

        let desc_count: usize = eval(&vm, "return #_G.folder:GetDescendants()");
        assert_eq!(desc_count, 4);
        assert!(world.get::<Children>(folder).is_some());
    }

    #[test]
    fn is_a_matches_class_and_bases() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(&vm, "_G.p = Instance.new('Part')");
        let (p, inst, base, player): (bool, bool, bool, bool) = eval(
            &vm,
            r#"
                local p = _G.p
                return p:IsA("Part"), p:IsA("Instance"), p:IsA("BasePart"), p:IsA("Player")
            "#,
        );
        assert!(p && inst && base);
        assert!(!player);
    }

    #[test]
    fn wait_for_child_finds_immediate_child() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            local folder = Instance.new("Folder")
            local part = Instance.new("Part")
            part.Name = "Ready"
            part.Parent = folder
            _G.found = folder:WaitForChild("Ready", 0).Name
        "#,
        );
        assert_eq!(global::<String>(&vm, "found"), "Ready");
    }

    #[test]
    fn wait_for_child_waits_for_late_child() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.folder = Instance.new("Folder")
            task.spawn(function()
                task.wait(0.05)
                local p = Instance.new("Part")
                p.Name = "Late"
                p.Parent = _G.folder
            end)
            task.spawn(function()
                local child = _G.folder:WaitForChild("Late", 2)
                _G.found = child and child.Name or "none"
            end)
        "#,
        );
        advance(&vm, 20, 10);
        assert_eq!(global::<String>(&vm, "found"), "Late");
    }

    #[test]
    fn wait_for_child_times_out() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.folder = Instance.new("Folder")
            task.spawn(function()
                _G.timed_out = _G.folder:WaitForChild("Never", 0.2) == nil
            end)
        "#,
        );
        advance(&vm, 25, 12);
        assert!(global::<bool>(&vm, "timed_out"));
    }

    #[test]
    fn clone_copies_class_properties_and_leaves_root_unparented() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            local folder = Instance.new("Folder")
            folder.Name = "ParentFolder"
            local p = Instance.new("Part")
            p.Name = "Src"
            p.Position = Vector3.new(10, 20, 30)
            p.Size = Vector3.new(8, 3, 5)
            p.Color = Color3.fromRGB(255, 0, 0)
            p.Parent = folder
            _G.p = p
        "#,
        );
        let original = entity_of(&vm, "p");

        let (name, class, px, py, pz, is_detached, is_same): (
            String,
            String,
            f64,
            f64,
            f64,
            bool,
            bool,
        ) = eval(
            &vm,
            r#"
                local c = _G.p:Clone()
                return c.Name, c.ClassName,
                       c.Position.X, c.Position.Y, c.Position.Z,
                       c.Parent == nil, c == _G.p
            "#,
        );
        assert_eq!(name, "Src");
        assert_eq!(class, "Part");
        assert_eq!((px, py, pz), (10.0, 20.0, 30.0));
        assert!(is_detached);
        assert!(!is_same);

        let cloned_entity = eval::<mlua::AnyUserData>(&vm, "return _G.p:Clone()");
        let cloned_entity = cloned_entity.borrow::<Instance>().unwrap().entity;
        assert_ne!(cloned_entity, original);
        assert!(world.get::<Brick>(cloned_entity).is_some());
        let original_transform = world.get::<Transform>(original).unwrap();
        let clone_transform = world.get::<Transform>(cloned_entity).unwrap();
        let network_transform = world
            .get::<crate::common::net::components::NetworkTransform>(cloned_entity)
            .unwrap();
        assert_eq!(clone_transform.scale, original_transform.scale);
        assert_eq!(network_transform.scale, original_transform.scale);
        assert!(world.get::<ChildOf>(cloned_entity).is_none());
        assert!(world.get::<ChildOf>(original).is_some());
    }

    #[test]
    fn clone_copies_script_code() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        let script = world
            .spawn((
                Name::new("S"),
                ServerScript {
                    code: "print('hello')".to_string(),
                    ..default()
                },
            ))
            .id();
        expose(&vm, "s", script);

        let cloned = eval::<mlua::AnyUserData>(&vm, "return _G.s:Clone()");
        let cloned = cloned.borrow::<Instance>().unwrap().entity;
        let cloned_code = world.get::<ServerScript>(cloned).unwrap().code.clone();
        assert_eq!(cloned_code, "print('hello')");
        assert!(!world.get::<ServerScript>(cloned).unwrap().started);
    }

    #[test]
    fn destroy_removes_the_entity_and_future_access_errors() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.p = Instance.new("Part")
            _G.p:Destroy()
        "#,
        );
        let part = entity_of(&vm, "p");
        assert!(
            world.get_entity(part).is_err(),
            "Destroy must despawn the entity"
        );

        let (index_ok, newindex_ok): (bool, bool) = eval(
            &vm,
            r#"
                local p = _G.p
                return pcall(function() return p.Name end),
                       pcall(function() p.Name = "x" end)
            "#,
        );
        assert!(!index_ok);
        assert!(!newindex_ok);
    }

    #[test]
    fn destroy_is_idempotent() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.p = Instance.new("Part")
            _G.p:Destroy()
            local ok = pcall(function() _G.p:Destroy() end)
            _G.double_destroy_ok = ok
        "#,
        );
        assert!(global::<bool>(&vm, "double_destroy_ok"));
    }

    #[test]
    fn instance_resolves_service_instances() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        world.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
        world.spawn(PlayersServiceContainer);
        world.spawn(LightingServiceContainer);
        world.spawn(crate::common::net::components::AssetServiceContainer);
        run_script(&vm, "_G.p = Instance.new('Part')");

        let (ws, pl, lg, asvc): (String, String, String, String) = eval(
            &vm,
            r#"
                return _G.p.Workspace.ClassName, _G.p.Players.ClassName, _G.p.Lighting.ClassName, _G.p.AssetService.ClassName
            "#,
        );
        assert_eq!(ws, "Workspace");
        assert_eq!(pl, "Players");
        assert_eq!(lg, "Lighting");
        assert_eq!(asvc, "AssetService");
    }

    #[test]
    fn touched_signal_connect_and_disconnect() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.p = Instance.new("Part")
            _G.conn = _G.p.Touched:Connect(function() end)
            _G.conn2 = _G.p.Touched:Connect(function() end)
        "#,
        );
        let part = entity_of(&vm, "p");
        assert_eq!(count_connections(&vm, part, "Touched"), 2);

        run_script(&vm, "_G.conn:Disconnect(); _G.conn:Disconnect()");
        assert_eq!(count_connections(&vm, part, "Touched"), 1);

        run_script(&vm, "_G.conn2:Disconnect()");
        assert_eq!(count_connections(&vm, part, "Touched"), 0);
        assert!(
            !vm.registry
                .lock()
                .unwrap()
                .connections
                .contains_key(&(part, "Touched")),
            "empty connection lists must be removed"
        );
    }

    #[test]
    fn find_service_entity_uses_cache_then_fallback() {
        let mut world = test_world();
        let entity = world.spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot)).id();

        assert_eq!(find_service_entity(&world, "Workspace"), Some(entity));
        assert_eq!(find_service_entity(&world, "Players"), None);

        world
            .resource_mut::<crate::scripting::vm::scheduler::ServiceEntities>()
            .workspace = Some(entity);
        assert_eq!(find_service_entity(&world, "Workspace"), Some(entity));

        world
            .resource_mut::<crate::scripting::vm::scheduler::ServiceEntities>()
            .workspace = Some(Entity::PLACEHOLDER);
        assert_eq!(find_service_entity(&world, "Workspace"), Some(entity));
    }

    #[test]
    fn image_id_always_carries_content_prefix() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.img = Instance.new("Image")
            _G.img.ID = 123
        "#,
        );
        let entity = entity_of(&vm, "img");
        let id: String = eval(&vm, "return _G.img.ID");
        assert_eq!(id, "image/123");
        assert_eq!(
            world
                .get::<crate::common::game::assets::components::Image>(entity)
                .unwrap()
                .asset_id,
            123
        );

        run_script(
            &vm,
            r#"
            _G.img.ID = "image/456"
        "#,
        );
        let id: String = eval(&vm, "return _G.img.ID");
        assert_eq!(id, "image/456");
        assert_eq!(
            world
                .get::<crate::common::game::assets::components::Image>(entity)
                .unwrap()
                .asset_id,
            456
        );

        let ok: bool = eval(&vm, r#"return pcall(function() _G.img.ID = "nope" end)"#);
        assert!(!ok, "non-content strings must be rejected");
        let ok: bool = eval(&vm, r#"return pcall(function() _G.img.ID = -3 end)"#);
        assert!(!ok, "negative ids must be rejected");
        let class: String = eval(&vm, "return _G.img.ClassName");
        assert_eq!(class, "Image");
    }

    #[test]
    fn image_face_exists_only_when_parented_to_a_part() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        let brick = spawn_brick(&mut world, "Brick");
        expose(&vm, "b", brick);
        run_script(
            &vm,
            r#"
            _G.img = Instance.new("Image")
        "#,
        );

        let is_nil: bool = eval(&vm, "return _G.img.Face == nil");
        assert!(is_nil, "standalone images have no Face property");
        let ok: bool = eval(&vm, r#"return pcall(function() _G.img.Face = "top" end)"#);
        assert!(!ok, "setting Face on a standalone image must error");

        run_script(&vm, "_G.img.Parent = _G.b");
        let default_face: String = eval(&vm, "return _G.img.Face");
        assert_eq!(default_face, "front");

        run_script(&vm, r#"_G.img.Face = "top""#);
        let face: String = eval(&vm, "return _G.img.Face");
        assert_eq!(face, "top");
        let image = entity_of(&vm, "img");
        assert_eq!(
            world
                .get::<crate::common::game::assets::components::Image>(image)
                .unwrap()
                .face,
            Some(crate::common::game::assets::components::ImageFace::Top)
        );

        for valid in ["bottom", "left", "right", "back", "Front", "BACK"] {
            run_script(&vm, &format!("_G.img.Face = {:?}", valid));
            assert_eq!(
                eval::<String>(&vm, "return _G.img.Face"),
                valid.to_lowercase(),
                "face {valid} must round-trip"
            );
        }

        let ok: bool = eval(
            &vm,
            r#"return pcall(function() _G.img.Face = "inside" end)"#,
        );
        assert!(!ok, "invalid face names must be rejected");

        run_script(&vm, "_G.img.Face = nil");
        let face: String = eval(&vm, "return _G.img.Face");
        assert_eq!(face, "front", "clearing Face falls back to the default");
    }

    #[test]
    fn clone_copies_image_asset() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.img = Instance.new("Image")
            _G.img.ID = 77
            _G.copy = _G.img:Clone()
        "#,
        );
        let copy = entity_of(&vm, "copy");
        let image = world
            .get::<crate::common::game::assets::components::Image>(copy)
            .unwrap();
        assert_eq!(image.asset_id, 77);
        let id: String = eval(&vm, "return _G.copy.ID");
        assert_eq!(id, "image/77");
    }

    #[test]
    fn asset_service_get_asset_creates_image_instance() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.img = game:GetService("AssetService"):GetAsset(42)
        "#,
        );
        let class: String = eval(&vm, "return _G.img.ClassName");
        assert_eq!(class, "Image");
        let id: String = eval(&vm, "return _G.img.ID");
        assert_eq!(id, "image/42");
        let entity = entity_of(&vm, "img");
        assert_eq!(
            world
                .get::<crate::common::game::assets::components::Image>(entity)
                .unwrap()
                .asset_id,
            42
        );
    }

    #[test]
    fn clone_copies_mesh_network_transform() {
        use crate::common::game::assets::components::Mesh;
        use crate::common::net::components::NetworkTransform;

        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(&vm, r#"_G.mesh = Instance.new("Mesh"); _G.mesh.ID = "mesh/100""#);
        let original = entity_of(&vm, "mesh");
        let transform = Transform {
            translation: Vec3::new(1.0, 2.0, 3.0),
            rotation: Quat::from_rotation_y(0.5),
            scale: Vec3::new(2.0, 3.0, 4.0),
        };
        world.entity_mut(original).insert(transform);

        run_script(&vm, "_G.copy = _G.mesh:Clone()");
        let copy = entity_of(&vm, "copy");
        let network_transform = world.get::<NetworkTransform>(copy).unwrap();
        assert_eq!(network_transform.translation, transform.translation);
        assert_eq!(network_transform.rotation, transform.rotation);
        assert_eq!(network_transform.scale, transform.scale);
        assert_eq!(world.get::<Mesh>(copy), world.get::<Mesh>(original));
        assert!(world.get::<Brick>(copy).is_none());
    }

    #[test]
    fn setting_mesh_id_creates_default_texture_child() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.mesh = Instance.new("Mesh")
            _G.mesh.ID = "mesh/100"
        "#,
        );
        let mesh_entity = entity_of(&vm, "mesh");

        let children: Vec<Entity> = world
            .get::<Children>(mesh_entity)
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        assert_eq!(
            children.len(),
            1,
            "mesh must have exactly one texture child"
        );
        let texture = world
            .get::<crate::common::game::assets::components::Texture>(children[0])
            .unwrap();
        assert_eq!(texture.asset_id, 100);
        assert!(!texture.is_decal);

        let (class, id, name): (String, String, String) = eval(
            &vm,
            r#"
                local tex = _G.mesh:GetChildren()[1]
                return tex.ClassName, tex.ID, tex.Name
            "#,
        );
        assert_eq!(class, "Texture");
        assert_eq!(id, "mesh/100");
        assert_eq!(name, "Texture");

        run_script(&vm, r#"_G.mesh.ID = "mesh/200""#);
        let children: Vec<Entity> = world
            .get::<Children>(mesh_entity)
            .map(|c| c.iter().collect())
            .unwrap_or_default();
        assert_eq!(children.len(), 1);
        let texture = world
            .get::<crate::common::game::assets::components::Texture>(children[0])
            .unwrap();
        assert_eq!(
            texture.asset_id, 200,
            "untouched default texture follows the mesh id"
        );
    }

    #[test]
    fn customized_texture_id_does_not_follow_mesh_id_change() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.mesh = Instance.new("Mesh")
            _G.mesh.ID = "mesh/100"
            local tex = _G.mesh:GetChildren()[1]
            tex.ID = "image/55"
            _G.tex = tex
        "#,
        );
        run_script(&vm, r#"_G.mesh.ID = "mesh/300""#);
        let texture = entity_of(&vm, "tex");
        let stored = world
            .get::<crate::common::game::assets::components::Texture>(texture)
            .unwrap();
        assert_eq!(stored.asset_id, 55, "custom decal ids are left alone");
        assert!(stored.is_decal);
        let id: String = eval(&vm, "return _G.tex.ID");
        assert_eq!(id, "image/55");
    }

    #[test]
    fn texture_id_setter_accepts_content_ids_and_numbers() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(
            &vm,
            r#"
            _G.mesh = Instance.new("Mesh")
            _G.mesh.ID = "mesh/1"
            _G.tex = _G.mesh:GetChildren()[1]
        "#,
        );

        run_script(&vm, r#"_G.tex.ID = "image/9""#);
        let id: String = eval(&vm, "return _G.tex.ID");
        assert_eq!(id, "image/9");

        run_script(&vm, "_G.tex.ID = 12");
        let id: String = eval(&vm, "return _G.tex.ID");
        assert_eq!(id, "image/12", "bare numbers are decals");

        run_script(&vm, r#"_G.tex.ID = "mesh/3""#);
        let id: String = eval(&vm, "return _G.tex.ID");
        assert_eq!(id, "mesh/3");

        let ok: bool = eval(&vm, r#"return pcall(function() _G.tex.ID = "bogus" end)"#);
        assert!(!ok, "invalid content ids must be rejected");
    }

    #[test]
    fn scripted_pixels_clone_and_clear_with_the_texture_id() {
        use crate::common::game::assets::components::{Texture, TexturePixels};
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(&vm, r#"
            _G.part = Instance.new("Part")
            _G.tex = Instance.new("Texture")
            _G.tex.Parent = _G.part
            local pixels = buffer.fromstring(string.char(255, 0, 0, 128))
            _G.tex:SetPixels(1, 1, pixels)
            _G.copy = _G.part:Clone()
            _G.accepted = pcall(function() _G.tex:SetPixels(2, 1, pixels) end)
        "#);
        let texture = entity_of(&vm, "tex");
        let copy = entity_of(&vm, "copy");
        let cloned_texture = world.get::<Children>(copy).unwrap()[0];
        assert!(!global::<bool>(&vm, "accepted"));
        assert!(world.get::<Texture>(cloned_texture).is_some());
        assert_eq!(
            world.get::<TexturePixels>(cloned_texture),
            world.get::<TexturePixels>(texture)
        );
        assert_eq!(world.get::<TexturePixels>(texture).unwrap().rgba, [255, 0, 0, 128]);
        run_script(&vm, "_G.tex.ID = 'image/123'");
        assert!(world.get::<TexturePixels>(texture).is_none());
        run_script(&vm, "_G.tex:Destroy()");
        assert!(world.get_entity(texture).is_err());
    }

    #[test]
    fn instance_new_supports_texture_class() {
        let mut world = test_world();
        let vm = test_vm(&mut world);
        run_script(&vm, "_G.t = Instance.new('Texture')");
        let class: String = eval(&vm, "return _G.t.ClassName");
        assert_eq!(class, "Texture");
        let id: String = eval(&vm, "return _G.t.ID");
        assert_eq!(id, "mesh/0", "standalone textures default to mesh/0");
    }
}
