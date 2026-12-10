use crate::common::game::bricks::components::Brick;
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

pub fn draw_entity_context_menu(
    ui: &mut egui::Ui,
    entity: Entity,
    commands: &mut Commands,
    selection: &mut ResMut<Selection>,
    copiedbuffer: &mut CopiedEntityBuffer,
    entities_query: &Query<
        (
            Entity,
            &mut Transform,
            &Name,
            Option<&ChildOf>,
            Option<&Children>,
            Option<&Brick>,
            Option<&mut crate::common::game::bricks::components::BrickShapeComponent>,
            &GlobalTransform,
            Option<&Mesh3d>,
            Option<
                &MeshMaterial3d<
                    ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::ShadowOpacityExtension,
                    >,
                >,
            >,
            Option<
                &MeshMaterial3d<
                    ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::StudsExtension,
                    >,
                >,
            >,
            Option<&mut crate::common::game::bricks::components::BrickPhysics>,
        ),
        Without<Camera3d>,
    >,
    history: &mut ResMut<crate::studio::tools::UndoRedoHistory>,
    studs_query: &Query<&crate::common::game::bricks::components::BrickStuds>,
    brick_colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    brick_materials: &Query<&crate::common::game::bricks::components::BrickMaterial>,
    mesh_assets: &Query<&crate::common::game::assets::components::Mesh>,
    texture_assets: &Query<&crate::common::game::assets::components::Texture>,
    sound_assets: &Query<&crate::common::game::assets::components::Sound>,
    spawn_locations: &Query<&crate::common::game::bricks::components::SpawnLocation>,
) -> bool {
    let mut closed = false;
    let is_surface = mesh_assets.contains(entity)
        || entities_query.get(entity).is_ok_and(|(_, _, _, _, _, brick, ..)| brick.is_some());
    if is_surface && ui.button("Add Texture").clicked() {
        let data = crate::common::game::bricks::data::BrickData::texture(entity);
        let texture = crate::common::game::bricks::data::spawn_from_data(commands, &data);
        history.push_command(crate::studio::tools::UndoCommand::Spawn { entity: texture, data });
        selection.entity = Some(texture);
        selection.entities = vec![texture];
        selection.workspace_selected = false;
        selection.players_selected = false;
        selection.lighting_selected = false;
        ui.close();
        return true;
    }
    if ui.button("Copy").clicked() {
        if let Ok((
            _,
            transform,
            name,
            _,
            children,
            brick_opt,
            shape_opt,
            _,
            mesh_opt,
            mat_opt,
            studs_mat_opt,
            phys_opt,
        )) = entities_query.get(entity)
        {
            copiedbuffer.transform = Some(*transform);
            copiedbuffer.mesh = mesh_opt.cloned();
            copiedbuffer.mesh_asset = mesh_assets.get(entity).ok().copied();
            copiedbuffer.sound_asset = sound_assets.get(entity).ok().copied();
            copiedbuffer.spawn_location = spawn_locations.get(entity).ok().copied();
            copiedbuffer.texture = texture_assets.get(entity).ok().copied();
            copiedbuffer.texture_children = crate::common::game::bricks::data::capture_texture_children(children, texture_assets, |child| {
                entities_query.get(child).ok().map(|(_, _, name, ..)| name.clone())
            });
            copiedbuffer.material = mat_opt.cloned();
            copiedbuffer.studs_material = studs_mat_opt.cloned();
            copiedbuffer.name = Some(name.to_string());
            copiedbuffer.is_brick = brick_opt.is_some();
            copiedbuffer.shape = shape_opt
                .as_ref()
                .map(|s| s.shape)
                .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
            copiedbuffer.physics = phys_opt.cloned();
            copiedbuffer.show_studs = studs_query.get(entity).map(|s| s.enabled).unwrap_or(true);
            copiedbuffer.color = brick_colors.get(entity).ok().map(|bc| bc.color);
            copiedbuffer.brick_material = brick_materials.get(entity).copied().unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic);
        }
        ui.close();
        closed = true;
    }
    if copiedbuffer.transform.is_some() {
        if ui.button("Paste").clicked() {
            let transform = copiedbuffer.transform.unwrap();
            let name = copiedbuffer.name.clone().unwrap();
            let mut newtransform = transform;
            newtransform.translation += Vec3::new(2.0, 0.0, 2.0);

            let new_entity = commands
                .spawn((
                    newtransform,
                    Name::new(format!("{} - Copy", name)),
                    Pickable::default(),
                ))
                .id();

            if let Some(ref mesh) = copiedbuffer.mesh {
                commands.entity(new_entity).insert(mesh.clone());
            }
            if let Some(ref mesh_asset) = copiedbuffer.mesh_asset {
                commands.entity(new_entity).insert(*mesh_asset);
            }
            if let Some(ref sound_asset) = copiedbuffer.sound_asset {
                commands.entity(new_entity).insert(*sound_asset);
            }
            if let Some(texture) = copiedbuffer.texture {
                commands.entity(new_entity).insert(texture);
            }
            crate::common::game::bricks::data::spawn_texture_children(commands, new_entity, &copiedbuffer.texture_children);
            if let Some(ref mat) = copiedbuffer.material {
                commands.entity(new_entity).insert(mat.clone());
            }
            if let Some(ref studs_mat) = copiedbuffer.studs_material {
                commands.entity(new_entity).insert(studs_mat.clone());
            }
            if copiedbuffer.is_brick {
                let mut new_entity_cmd = commands.entity(new_entity);
                new_entity_cmd.insert((
                    Brick,
                    crate::common::game::bricks::components::BrickShapeComponent {
                        shape: copiedbuffer.shape,
                    },
                    crate::common::game::bricks::components::BrickStuds {
                        enabled: copiedbuffer.show_studs,
                    },
                    crate::common::game::bricks::components::BrickColor {
                        color: copiedbuffer.color.unwrap_or(Color::srgb(0.84, 0.24, 0.16)),
                    },
                    copiedbuffer.brick_material,
                ));
            }
            if let Some(spawn_location) = copiedbuffer.spawn_location {
                commands.entity(new_entity).insert(spawn_location);
            }
            if let Some(phys) = copiedbuffer.physics {
                let layers = if phys.player_can_collide {
                    avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF)
                } else {
                    avian3d::prelude::CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD)
                };
                commands.entity(new_entity).insert((phys, layers));
            } else if copiedbuffer.is_brick {
                commands.entity(new_entity).insert((
                    crate::common::game::bricks::components::BrickPhysics::default(),
                    avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                ));
            }

            let data = crate::common::game::bricks::data::BrickData {
                global_transform: None,
                spawn_location: copiedbuffer.spawn_location,
                texture: copiedbuffer.texture,
                texture_children: copiedbuffer.texture_children.clone(),
                transform: newtransform,
                name: format!("{} - Copy", name),
                is_brick: copiedbuffer.is_brick,
                shape: copiedbuffer.shape,
                mesh: copiedbuffer.mesh.clone(),
                mesh_asset: copiedbuffer.mesh_asset,
                sound_asset: copiedbuffer.sound_asset,
                standard_material: copiedbuffer.material.clone(),
                studs_material: copiedbuffer.studs_material.clone(),
                parent: None,
                physics: copiedbuffer.physics.clone(),
                studs: copiedbuffer.show_studs,
                color: copiedbuffer.color,
                material: copiedbuffer.brick_material,
            };

            history.push_command(crate::studio::tools::UndoCommand::Spawn {
                entity: new_entity,
                data,
            });

            selection.entity = Some(new_entity);
            selection.entities = vec![new_entity];
            selection.workspace_selected = false;
            selection.players_selected = false;

            ui.close();
            closed = true;
        }
    }
    if ui.button("Duplicate").clicked() {
        if let Some(mut data) = crate::common::game::bricks::data::capture_brick_data(
            entity,
            entities_query,
            studs_query,
            brick_colors,
            brick_materials,
            mesh_assets,
            sound_assets,
            texture_assets,
            spawn_locations,
        ) {
            data.name.push_str(" - Copy");
            let new_entity = crate::common::game::bricks::data::spawn_from_data(commands, &data);
            history.push_command(crate::studio::tools::UndoCommand::Spawn {
                entity: new_entity,
                data,
            });

            selection.entity = Some(new_entity);
            selection.entities = vec![new_entity];
            selection.workspace_selected = false;
            selection.players_selected = false;

            ui.close();
            closed = true;
        }
    }
    if ui.button("Delete").clicked() {
        let targets = if selection.entities.contains(&entity) {
            selection.entities.clone()
        } else {
            vec![entity]
        };
        let undo = crate::studio::tools::delete_with_texture_children(
            commands,
            targets,
            |entity| crate::common::game::bricks::data::capture_brick_data(
                entity,
                entities_query,
                studs_query,
                brick_colors,
                brick_materials,
                mesh_assets,
                sound_assets,
                texture_assets,
                spawn_locations,
            ),
        );
        history.push_commands(undo);
        if selection.entities.contains(&entity) || selection.entity == Some(entity) {
            selection.entity = None;
            selection.entities.clear();
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = false;
        }
        ui.close();
        closed = true;
    }
    closed
}
