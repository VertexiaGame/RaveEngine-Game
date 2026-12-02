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
) -> bool {
    let mut closed = false;
    if ui.button("Copy").clicked() {
        if let Ok((
            _,
            transform,
            name,
            _,
            _,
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
            copiedbuffer.texture = texture_assets.get(entity).ok().copied();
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
                let texture_entity = commands
                    .spawn((Name::new("Texture"), Transform::default(), texture))
                    .id();
                commands.entity(new_entity).add_child(texture_entity);
            }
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
        if let Ok((
            _,
            transform,
            name,
            child_of_opt,
            _,
            brick_opt,
            shape_opt,
            _,
            mesh_opt,
            mat_opt,
            studs_mat_opt,
            phys_opt,
        )) = entities_query.get(entity)
        {
            let newtransform = *transform;

            let new_entity = commands
                .spawn((
                    newtransform,
                    Name::new(format!("{} - Copy", name.as_str())),
                    Pickable::default(),
                ))
                .id();

            if let Some(mesh) = mesh_opt {
                commands.entity(new_entity).insert(mesh.clone());
            }
            if let Ok(sound) = sound_assets.get(entity) {
                commands.entity(new_entity).insert(*sound);
            }
            if let Ok(texture) = texture_assets.get(entity) {
                let texture_entity = commands
                    .spawn((Name::new("Texture"), Transform::default(), *texture))
                    .id();
                commands.entity(new_entity).add_child(texture_entity);
            }
            if let Some(mat) = mat_opt {
                commands.entity(new_entity).insert(mat.clone());
            }
            if let Some(studs_mat) = studs_mat_opt {
                commands.entity(new_entity).insert(studs_mat.clone());
            }
            let shape = shape_opt
                .as_ref()
                .map(|s| s.shape)
                .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
            if brick_opt.is_some() {
                let mut new_entity_cmd = commands.entity(new_entity);
                new_entity_cmd.insert((
                    Brick,
                    crate::common::game::bricks::components::BrickShapeComponent { shape },
                    crate::common::game::bricks::components::BrickStuds {
                        enabled: studs_query.get(entity).map(|s| s.enabled).unwrap_or(true),
                    },
                    crate::common::game::bricks::components::BrickColor {
                        color: brick_colors
                            .get(entity)
                            .map(|bc| bc.color)
                            .unwrap_or(Color::srgb(0.84, 0.24, 0.16)),
                    },
                    brick_materials.get(entity).copied().unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic),
                ));
            }
            if let Some(phys) = phys_opt {
                let layers = if phys.player_can_collide {
                    avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF)
                } else {
                    avian3d::prelude::CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD)
                };
                commands.entity(new_entity).insert((phys.clone(), layers));
            } else if brick_opt.is_some() {
                commands.entity(new_entity).insert((
                    crate::common::game::bricks::components::BrickPhysics::default(),
                    avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                ));
            }

            let parent_entity = child_of_opt.map(|co| co.parent());
            if let Some(p) = parent_entity {
                if let Ok(mut p_cmd) = commands.get_entity(p) {
                    p_cmd.add_child(new_entity);
                }
            }

            let data = crate::common::game::bricks::data::BrickData {
                transform: newtransform,
                name: format!("{} - Copy", name.as_str()),
                is_brick: brick_opt.is_some(),
                shape,
                mesh: mesh_opt.cloned(),
                mesh_asset: mesh_assets.get(entity).ok().copied(),
                sound_asset: sound_assets.get(entity).ok().copied(),
                standard_material: mat_opt.cloned(),
                studs_material: studs_mat_opt.cloned(),
                parent: parent_entity,
                physics: phys_opt.cloned(),
                studs: studs_query.get(entity).map(|s| s.enabled).unwrap_or(true),
                color: brick_colors.get(entity).ok().map(|bc| bc.color),
                material: brick_materials.get(entity).copied().unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic),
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
    if ui.button("Delete").clicked() {
        let targets = if selection.entities.contains(&entity) {
            selection.entities.clone()
        } else {
            vec![entity]
        };
        let mut undo_commands = Vec::new();
        for target in targets {
            if let Some(data) = crate::common::game::bricks::data::capture_brick_data(
                target,
                entities_query,
                studs_query,
                brick_colors,
                brick_materials,
                mesh_assets,
                sound_assets,
            ) {
                undo_commands.push(crate::studio::tools::UndoCommand::Delete { entity: target, data });
            }
            commands.entity(target).try_despawn();
        }
        history.push_commands(undo_commands);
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
