use crate::common::game::assets::components::{Image as ImageAsset, Mesh as MeshAsset, Sound};
use crate::common::game::bricks::brick_bounding_half_extents;
use crate::common::game::bricks::components::{Brick, BrickPhysics, BrickShape, SpawnLocation};
use crate::common::game::bricks::data::{BrickData, BrickSpawnerCount, spawn_from_data};
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use crate::studio::ui::{components, visuals as theme};
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

pub(super) const PART_ITEMS: [(&str, BrickShape, bool); 6] = [
    ("Block", BrickShape::Block, false),
    ("Sphere", BrickShape::Sphere, false),
    ("Cylinder", BrickShape::Cylinder, false),
    ("Wedge", BrickShape::Wedge, false),
    ("CornerWedge", BrickShape::CornerWedge, false),
    ("SpawnLocation", BrickShape::Block, true),
];

#[derive(Clone, Copy)]
pub(super) enum ScriptKind {
    Server,
    Local,
    Module,
}

impl ScriptKind {
    pub(super) const ALL: [Self; 3] = [Self::Server, Self::Local, Self::Module];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Server => "Script",
            Self::Local => "LocalScript",
            Self::Module => "ModuleScript",
        }
    }

    pub(super) fn spawn(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let mut entity = commands.spawn(Name::new(self.label()));
        match self {
            Self::Server => entity.insert(ServerScript {
                code: "print(\"Hello World from Server!\")\n".into(),
                enabled: true,
                started: false,
                running_code: String::new(),
            }),
            Self::Local => entity.insert((
                LocalScript {
                    code: "print(\"Hello World from Local!\")\n".into(),
                    enabled: true,
                    started: false,
                    running_code: String::new(),
                },
                lightyear::prelude::Replicate::default(),
            )),
            Self::Module => entity.insert((
                ModuleScript {
                    code: "local module = {}\nreturn module\n".into(),
                },
                lightyear::prelude::Replicate::default(),
            )),
        };
        if let Some(parent) = parent {
            entity.insert(ChildOf(parent));
        }
        entity.id()
    }
}

enum AddItem {
    Part(BrickShape, bool),
    Script(ScriptKind),
    Image,
    Decal,
    Mesh,
    Sound,
    Texture,
}

fn draw_add_items(ui: &mut egui::Ui, accepts_decal: bool, is_logged_in: bool) -> Option<AddItem> {
    let search_id = ui.make_persistent_id("add_search");
    let opening = ui.ctx().read_response(search_id).is_none();
    let mut search = if opening {
        String::new()
    } else {
        ui.data(|data| data.get_temp::<String>(search_id))
            .unwrap_or_default()
    };
    let input = ui.add(
        egui::TextEdit::singleline(&mut search)
            .id(search_id)
            .hint_text("Search objects")
            .desired_width(168.0),
    );
    if opening {
        input.request_focus();
    }
    if opening || input.changed() {
        ui.data_mut(|data| data.insert_temp(search_id, search.clone()));
    }

    components::divider(ui);
    let query = search.to_lowercase();
    let parts = PART_ITEMS.map(|(label, shape, is_spawn)| {
        let keywords = if is_spawn { "part spawnpoint" } else { "part" };
        (label, keywords, AddItem::Part(shape, is_spawn), true)
    });
    let scripts = ScriptKind::ALL.map(|kind| {
        let keywords = if matches!(kind, ScriptKind::Server) {
            "server"
        } else {
            ""
        };
        (kind.label(), keywords, AddItem::Script(kind), true)
    });
    let assets = [
        ("Image", "", AddItem::Image, is_logged_in),
        ("Mesh", "meshpart", AddItem::Mesh, is_logged_in),
        ("Sound", "audio", AddItem::Sound, is_logged_in),
        ("Texture", "", AddItem::Texture, true),
    ];
    let decal = accepts_decal.then_some(("Decal", "image", AddItem::Decal, is_logged_in));

    egui::ScrollArea::vertical()
        .max_height(240.0)
        .show(ui, |ui| {
            let mut found = false;
            for (label, keywords, item, enabled) in
                parts.into_iter().chain(scripts).chain(assets).chain(decal)
            {
                let label_text = label.to_lowercase();
                if !query
                    .split_whitespace()
                    .all(|term| label_text.contains(term) || keywords.contains(term))
                {
                    continue;
                }
                found = true;
                if ui
                    .add_enabled(enabled, egui::Button::new(label))
                    .on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP)
                    .clicked()
                {
                    return Some(item);
                }
            }
            if !found {
                ui.label("No matching objects");
            }
            None
        })
        .inner
}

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
    image_asset: impl Fn(Entity) -> Option<crate::common::game::assets::components::Image>,
    sound_assets: &Query<&crate::common::game::assets::components::Sound>,
    spawn_locations: &Query<&crate::common::game::bricks::components::SpawnLocation>,
    count: &mut BrickSpawnerCount,
    studs_enabled: bool,
    is_logged_in: bool,
) {
    if let Ok((_, _, _, _, _, brick, shape, global, ..)) = entities_query.get(entity)
        && (brick.is_some() || mesh_assets.contains(entity))
    {
        let target_shape = shape.map_or(BrickShape::Block, |shape| shape.shape);
        let accepts_decal =
            brick.is_some() && shape.is_some_and(|shape| shape.shape == BrickShape::Block);
        let (_, added) = egui::containers::menu::SubMenuButton::new("Add")
            .config(
                egui::containers::menu::MenuConfig::new()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
            )
            .ui(ui, |ui| draw_add_items(ui, accepts_decal, is_logged_in));
        if let Some(item) = added.and_then(|menu| menu.inner) {
            let data = match item {
                AddItem::Part(new_shape, is_spawn) => part_above(
                    global,
                    target_shape,
                    new_shape,
                    is_spawn,
                    count,
                    studs_enabled,
                ),
                AddItem::Script(kind) => {
                    let script = kind.spawn(commands, Some(entity));
                    selection.replace_entities(vec![script]);
                    ui.close();
                    return;
                }
                AddItem::Image => BrickData {
                    transform: Transform::from_translation(
                        part_top(global, target_shape) + Vec3::Y * 0.001,
                    )
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(2.0 * 0.28, 2.0 * 0.28, 0.001)),
                    image: Some(ImageAsset::default()),
                    ..BrickData::object("Image", None)
                },
                AddItem::Decal => BrickData::decal(entity),
                AddItem::Mesh => BrickData {
                    mesh_asset: Some(MeshAsset::default()),
                    physics: Some(BrickPhysics::default()),
                    ..BrickData::object("Mesh", Some(entity))
                },
                AddItem::Sound => BrickData {
                    sound_asset: Some(Sound::default()),
                    ..BrickData::object("Sound", Some(entity))
                },
                AddItem::Texture => BrickData::texture(entity),
            };
            let entity = spawn_from_data(commands, &data);
            history.push_command(crate::studio::tools::UndoCommand::Spawn { entity, data });
            selection.replace_entities(vec![entity]);
            ui.close();
            return;
        }
    }
    let capture = |entity| {
        crate::common::game::bricks::data::capture_brick_data(
            entity,
            entities_query,
            studs_query,
            brick_colors,
            brick_materials,
            mesh_assets,
            sound_assets,
            texture_assets,
            &image_asset,
            spawn_locations,
        )
    };
    let names = || {
        entities_query
            .iter()
            .map(|(_, _, name, ..)| name.to_string())
            .collect()
    };
    if ui.button("Copy").clicked() {
        if let Some(data) = capture(entity) {
            copiedbuffer.0 = Some(data);
        }
        ui.close();
    }
    if copiedbuffer.0.is_some() && ui.button("Paste").clicked() {
        copiedbuffer.paste(commands, history, selection, 2.0, names());
        ui.close();
    }
    if ui.button("Duplicate").clicked() {
        let targets = if selection.entities.contains(&entity) {
            selection.entities.clone()
        } else {
            vec![entity]
        };
        crate::studio::tools::duplicate_selection(
            commands,
            selection,
            history,
            targets,
            capture,
            names(),
        );
        ui.close();
    }
    components::divider(ui);
    if ui
        .add(
            egui::Button::new(egui::RichText::new("Delete").color(theme::ERROR))
                .frame_when_inactive(false),
        )
        .clicked()
    {
        let targets = if selection.entities.contains(&entity) {
            selection.entities.clone()
        } else {
            vec![entity]
        };
        let undo = crate::studio::tools::delete_with_visual_children(commands, targets, capture);
        history.push_commands(undo);
        if selection.entities.contains(&entity) || selection.entity == Some(entity) {
            selection.entity = None;
            selection.entities.clear();
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = false;
        }
        ui.close();
    }
}

fn part_top(target: &GlobalTransform, shape: BrickShape) -> Vec3 {
    let axes = target.affine().matrix3;
    let height = Vec3::new(axes.x_axis.y, axes.y_axis.y, axes.z_axis.y)
        .abs()
        .dot(brick_bounding_half_extents(shape));
    target.translation() + Vec3::Y * height
}

fn part_above(
    target: &GlobalTransform,
    target_shape: BrickShape,
    shape: BrickShape,
    is_spawn: bool,
    count: &mut BrickSpawnerCount,
    studs: bool,
) -> BrickData {
    let scale = if is_spawn {
        SpawnLocation::SIZE_SCALE
    } else {
        Vec3::ONE
    };
    let position =
        part_top(target, target_shape) + Vec3::Y * (brick_bounding_half_extents(shape).y * scale.y);
    let name = if is_spawn {
        "SpawnLocation".to_owned()
    } else {
        let name = format!("{}{}", shape.default_name_prefix(), count.count);
        count.count += 1;
        name
    };
    BrickData {
        spawn_location: is_spawn.then(SpawnLocation::default),
        transform: Transform::from_translation(position).with_scale(scale),
        is_brick: true,
        shape,
        studs,
        color: is_spawn.then(|| Color::srgb(0.82, 0.84, 0.88)),
        ..BrickData::object(name, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(ctx: &egui::Context, input: Option<&str>, accepts_decal: bool) -> Vec<String> {
        let output = ctx.run_ui(
            egui::RawInput {
                events: input
                    .map(|text| egui::Event::Text(text.into()))
                    .into_iter()
                    .collect(),
                ..default()
            },
            |ui| {
                draw_add_items(ui, accepts_decal, true);
            },
        );
        output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn add_search_keeps_query_and_filters_incompatible_objects() {
        let ctx = egui::Context::default();
        labels(&ctx, None, true);
        labels(&ctx, Some("DeCaL"), true);

        let matching = labels(&ctx, None, true);
        assert!(matching.iter().any(|label| label == "Decal"));
        assert!(!matching.iter().any(|label| label == "Block"));

        let incompatible = labels(&ctx, None, false);
        assert!(incompatible.iter().any(|label| label == "No matching objects"));
        assert!(!incompatible.iter().any(|label| label == "Decal"));
    }
}
