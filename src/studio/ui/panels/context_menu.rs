use crate::common::game::assets::components::{Image as ImageAsset, Mesh as MeshAsset, Sound};
use crate::common::game::bricks::brick_bounding_half_extents;
use crate::common::game::bricks::components::{Brick, BrickPhysics, BrickShape, SpawnLocation};
use crate::common::game::bricks::data::{BrickData, BrickSpawnerCount, spawn_from_data};
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use crate::studio::ui::assets::StudioTextures;
use crate::studio::ui::tool_objects::{ToolScene, insert_tool};
use crate::studio::ui::{components, visuals as theme};
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

const PART_ITEMS: [(&str, BrickShape, bool); 6] = [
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum AddParent {
    Workspace,
    OtherService,
    StarterPack,
    Tool,
    ToolPart,
    Part { accepts_decal: bool },
}

pub(super) fn selected_container(
    scene: &ToolScene,
    selection: &Selection,
) -> Option<(AddParent, Entity)> {
    let entity = selection.entity?;
    if scene.is_starter_pack(entity) {
        return Some((AddParent::StarterPack, entity));
    }
    scene.tool_owner(entity).map(|tool| (AddParent::Tool, tool))
}

pub(super) enum AddItem {
    Tool,
    Part(BrickShape, bool),
    Script(ScriptKind),
    Image,
    Decal,
    Mesh,
    Sound,
    Texture,
    Detector(bool),
}

impl AddParent {
    fn accepts(self, item: &AddItem) -> bool {
        match self {
            Self::OtherService => false,
            Self::StarterPack => matches!(item, AddItem::Tool),
            Self::Tool => matches!(
                item,
                AddItem::Part(_, false) | AddItem::Mesh | AddItem::Script(_)
            ),
            Self::ToolPart => matches!(item, AddItem::Detector(_)) || Self::Tool.accepts(item),
            Self::Workspace => !matches!(item, AddItem::Decal | AddItem::Texture | AddItem::Detector(_)),
            Self::Part { accepts_decal } => match item {
                AddItem::Tool => false,
                AddItem::Decal => accepts_decal,
                _ => true,
            },
        }
    }
}

pub(super) fn draw_add_items(
    ui: &mut egui::Ui,
    parent: AddParent,
    is_logged_in: bool,
    icons: &StudioTextures,
) -> Option<AddItem> {
    ui.set_min_width(205.0);
    let search_id = ui.make_persistent_id(("add_search", parent));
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
            .desired_width(190.0),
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
        (label, keywords, AddItem::Part(shape, is_spawn), false)
    });
    let scripts = ScriptKind::ALL.map(|kind| {
        let keywords = if matches!(kind, ScriptKind::Server) {
            "server"
        } else {
            ""
        };
        (kind.label(), keywords, AddItem::Script(kind), false)
    });
    let assets = [
        ("Image", "", AddItem::Image, true),
        ("Decal", "image", AddItem::Decal, true),
        ("Mesh", "meshpart", AddItem::Mesh, true),
        ("Sound", "audio", AddItem::Sound, true),
        ("Texture", "", AddItem::Texture, false),
    ];
    let tool = ("Tool", "gameplay inventory", AddItem::Tool, false);
    let detectors = [
        ("ClickDetector", "input click", AddItem::Detector(false), false),
        ("DragDetector", "input drag", AddItem::Detector(true), false),
    ];
    let [block, sphere, cylinder, wedge, corner_wedge, spawn] = parts;
    let entries = if parent == AddParent::StarterPack {
        [tool, spawn, block, sphere, cylinder, wedge, corner_wedge]
    } else {
        [block, sphere, cylinder, wedge, corner_wedge, tool, spawn]
    };
    let height = (ui.ctx().content_rect().height() * 0.55).min(390.0);
    egui::ScrollArea::vertical()
        .id_salt(parent)
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([true, false])
        .show(ui, |ui| {
            let mut last_category = None;
            for (label, keywords, item, requires_login) in entries.into_iter().chain(detectors).chain(scripts).chain(assets) {
                let label_text = label.to_lowercase();
                if !query
                    .split_whitespace()
                    .all(|term| label_text.contains(term) || keywords.contains(term))
                {
                    continue;
                }
                let category = match item {
                    AddItem::Part(_, false) => "Parts",
                    AddItem::Part(_, true) | AddItem::Tool | AddItem::Detector(_) => "Gameplay",
                    AddItem::Script(_) => "Scripts",
                    _ => "Assets",
                };
                if last_category != Some(category) {
                    ui.label(
                        egui::RichText::new(category)
                            .color(theme::MUTED)
                            .size(12.0)
                            .strong(),
                    );
                    last_category = Some(category);
                }
                let icon = match item {
                    AddItem::Part(..) => icons.brick_tex,
                    AddItem::Tool => icons.tool_tex,
                    AddItem::Detector(drag) => icons.detector(drag),
                    AddItem::Script(ScriptKind::Server) => icons.script_tex,
                    AddItem::Script(ScriptKind::Local) => icons.localscript_tex,
                    AddItem::Script(ScriptKind::Module) => icons.modulescript_tex,
                    AddItem::Image | AddItem::Decal => icons.image_tex,
                    AddItem::Mesh => icons.mesh_tex,
                    AddItem::Sound => icons.sound_tex,
                    AddItem::Texture => icons.texture_tex,
                };
                let compatible = parent.accepts(&item);
                let mut row = ui.add_enabled(
                    compatible && (!requires_login || is_logged_in),
                    egui::Button::image_and_text((icon, egui::vec2(16.0, 16.0)), label),
                );
                if compatible && requires_login {
                    row = row.on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP);
                }
                if row.clicked() {
                    return Some(item);
                }
            }
            if last_category.is_none() {
                ui.label("No matching objects");
            }
            None
        })
        .inner
}

pub(in crate::studio::ui) fn draw_entity_context_menu(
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
    icons: &StudioTextures,
    tool_scene: &ToolScene,
    edits: &mut MessageWriter<crate::studio::tools::StudioEditAction>,
) {
    if let Ok((_, _, _, _, _, brick, shape, global, ..)) = entities_query.get(entity) {
        let target = if tool_scene.is_starter_pack(entity) {
            Some((AddParent::StarterPack, entity))
        } else if tool_scene.is_tool(entity) {
            Some((AddParent::Tool, entity))
        } else if brick.is_some() || mesh_assets.contains(entity) {
            Some((AddParent::Part {
                accepts_decal: brick.is_some()
                    && shape.is_some_and(|shape| shape.shape == BrickShape::Block),
            }, entity))
        } else {
            None
        };
        if let Some((parent, target)) = target {
            insert_from_menu(
                ui,
                commands,
                history,
                selection,
                parent,
                Some(target),
                global,
                shape.map_or(BrickShape::Block, |shape| shape.shape),
                count,
                studs_enabled,
                is_logged_in,
                icons,
            );
            if parent == AddParent::StarterPack {
                return;
            }
        }
    }
    if tool_scene.can_set_handle(entity) && ui.button("Set as Handle").clicked() {
        tool_scene.set_handle(commands, entity);
        ui.close();
        return;
    }
    if tool_scene.is_tool(entity) {
        for (label, action) in [
            ("Cut", crate::studio::tools::StudioEditAction::Cut),
            ("Copy", crate::studio::tools::StudioEditAction::Copy),
            (
                "Duplicate",
                crate::studio::tools::StudioEditAction::Duplicate,
            ),
            ("Delete", crate::studio::tools::StudioEditAction::Delete),
        ] {
            if ui.button(label).clicked() {
                selection.replace_entities(vec![entity]);
                edits.write(action);
                ui.close();
            }
        }
        return;
    }
    let capture = |entity| {
        if let Some(script) = tool_scene.capture_script(entity) {
            return Some(script);
        }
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
            &tool_scene.detectors,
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

pub(super) fn insert_from_menu(
    ui: &mut egui::Ui,
    commands: &mut Commands,
    history: &mut crate::studio::tools::UndoRedoHistory,
    selection: &mut Selection,
    parent: AddParent,
    entity: Option<Entity>,
    global: &GlobalTransform,
    shape: BrickShape,
    count: &mut BrickSpawnerCount,
    studs_enabled: bool,
    is_logged_in: bool,
    icons: &StudioTextures,
) {
    let (_, added) = egui::containers::menu::SubMenuButton::new("Add")
        .config(
            egui::containers::menu::MenuConfig::new()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        )
        .ui(ui, |ui| draw_add_items(ui, parent, is_logged_in, icons));
    if let Some(item) = added.and_then(|menu| menu.inner) {
        spawn_added_item(
            ui,
            commands,
            history,
            selection,
            parent,
            entity,
            global,
            shape,
            count,
            studs_enabled,
            item,
        );
    }
}

pub(super) fn insert_into(
    ui: &mut egui::Ui,
    commands: &mut Commands,
    history: &mut crate::studio::tools::UndoRedoHistory,
    selection: &mut Selection,
    parent: AddParent,
    entity: Entity,
    count: &mut BrickSpawnerCount,
    studs_enabled: bool,
    is_logged_in: bool,
    icons: &StudioTextures,
) {
    if let Some(item) = draw_add_items(ui, parent, is_logged_in, icons) {
        spawn_added_item(
            ui,
            commands,
            history,
            selection,
            parent,
            Some(entity),
            &GlobalTransform::IDENTITY,
            BrickShape::Block,
            count,
            studs_enabled,
            item,
        );
    }
}

pub(super) fn spawn_added_item(
    ui: &mut egui::Ui,
    commands: &mut Commands,
    history: &mut crate::studio::tools::UndoRedoHistory,
    selection: &mut Selection,
    parent: AddParent,
    entity: Option<Entity>,
    global: &GlobalTransform,
    shape: BrickShape,
    count: &mut BrickSpawnerCount,
    studs_enabled: bool,
    item: AddItem,
) {
    let mut data = match item {
        AddItem::Tool => {
            insert_tool(
                commands,
                history,
                selection,
                entity.filter(|_| parent == AddParent::StarterPack),
                Vec3::new(0.0, 0.14, 0.0),
            );
            ui.close();
            return;
        }
        AddItem::Part(new_shape, is_spawn) => {
            part_above(global, shape, new_shape, is_spawn, count, studs_enabled)
        }
        AddItem::Script(kind) if parent == AddParent::Tool => {
            BrickData {
                server_script: Some(crate::common::core::vrtx::VrtxScript {
                    name: kind.label().into(),
                    script_type: match kind { ScriptKind::Server => 0, ScriptKind::Local => 1, ScriptKind::Module => 2 },
                    code: String::new(),
                    parent_name: None,
                    enabled: true,
                }),
                ..BrickData::object(kind.label(), entity)
            }
        }
        AddItem::Script(kind) => {
            let script = kind.spawn(commands, entity);
            selection.replace_entities(vec![script]);
            ui.close();
            return;
        }
        AddItem::Image => BrickData {
            transform: Transform::from_translation(part_top(global, shape) + Vec3::Y * 0.001)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(2.0 * 0.28, 2.0 * 0.28, 0.001)),
            image: Some(ImageAsset::default()),
            ..BrickData::object("Image", None)
        },
        AddItem::Decal => BrickData::decal(entity.expect("decal parent")),
        AddItem::Mesh => BrickData {
            mesh_asset: Some(MeshAsset::default()),
            physics: Some(BrickPhysics::default()),
            ..BrickData::object("Mesh", entity)
        },
        AddItem::Sound => BrickData {
            sound_asset: Some(Sound::default()),
            ..BrickData::object("Sound", entity)
        },
        AddItem::Texture => BrickData::texture(entity.expect("texture parent")),
        AddItem::Detector(drag) => {
            let detector = crate::common::game::detectors::ClickDetector::new(drag);
            BrickData::detector(detector.class_name(), detector, entity)
        }
    };
    if parent == AddParent::Tool {
        if data.is_brick {
            data.transform.translation = Vec3::ZERO;
        }
        data.parent = entity;
    }
    let entity = spawn_from_data(commands, &data);
    history.push_command(crate::studio::tools::UndoCommand::Spawn { entity, data });
    selection.replace_entities(vec![entity]);
    ui.close();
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
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn adding_a_part_with_the_handle_selected_keeps_it_inside_the_tool() {
        use crate::common::game::tools::{HANDLE_NAME, StarterPack, Tool, capture_held_tool};

        let mut world = World::new();
        let pack = world.spawn(StarterPack).id();
        let tool = world.spawn((Tool::default(), Name::new("Tool"), ChildOf(pack))).id();
        let offset = Transform::from_xyz(0.5, 1.0, 0.0);
        let handle = world.spawn((Name::new(HANDLE_NAME), Brick, offset, ChildOf(tool))).id();
        world.insert_resource(Selection {
            entity: Some(handle),
            ..default()
        });
        let (parent, target) = world
            .run_system_once(|scene: ToolScene, selection: Res<Selection>| {
                selected_container(&scene, &selection).unwrap()
            })
            .unwrap();
        assert!(parent == AddParent::Tool);
        let mut selection = world.remove_resource::<Selection>().unwrap();
        let mut history = crate::studio::tools::UndoRedoHistory::default();
        let mut count = BrickSpawnerCount::default();
        let _ = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            spawn_added_item(
                ui,
                &mut world.commands(),
                &mut history,
                &mut selection,
                parent,
                Some(target),
                &GlobalTransform::IDENTITY,
                BrickShape::Block,
                &mut count,
                false,
                AddItem::Part(BrickShape::Block, false),
            );
        });
        world.flush();
        let part = selection.entity.unwrap();
        assert_eq!(world.get::<ChildOf>(part).unwrap().parent(), tool);
        let model = capture_held_tool(&world, tool).unwrap();
        assert_eq!(model.bricks.len(), 2);
    }

    #[test]
    fn adding_detectors_to_a_tool_part_parents_them_to_the_part() {
        use crate::common::game::detectors::ClickDetector;
        use crate::common::game::tools::Tool;

        let mut world = World::new();
        let tool = world.spawn(Tool::default()).id();
        let part = world.spawn((Brick, ChildOf(tool))).id();
        let mut selection = Selection::default();
        let mut history = crate::studio::tools::UndoRedoHistory::default();
        let mut count = BrickSpawnerCount::default();
        for drag in [false, true] {
            let item = AddItem::Detector(drag);
            assert!(!AddParent::Workspace.accepts(&item));
            assert!(!AddParent::Tool.accepts(&item));
            assert!(AddParent::Part { accepts_decal: false }.accepts(&item));
            assert!(AddParent::ToolPart.accepts(&item));
            let _ = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                spawn_added_item(
                    ui,
                    &mut world.commands(),
                    &mut history,
                    &mut selection,
                    AddParent::ToolPart,
                    Some(part),
                    &GlobalTransform::IDENTITY,
                    BrickShape::Block,
                    &mut count,
                    false,
                    AddItem::Detector(drag),
                );
            });
            world.flush();
            let detector = selection.entity.unwrap();
            assert_eq!(world.get::<ChildOf>(detector).unwrap().parent(), part);
            assert_eq!(world.get::<ClickDetector>(detector).unwrap().drag.is_some(), drag);
        }
    }

    fn labels(ctx: &egui::Context, input: Option<&str>, parent: AddParent) -> Vec<String> {
        let output = ctx.run_ui(
            egui::RawInput {
                events: input
                    .map(|text| egui::Event::Text(text.into()))
                    .into_iter()
                    .collect(),
                ..default()
            },
            |ui| {
                draw_add_items(ui, parent, true, &StudioTextures::default());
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
        labels(
            &ctx,
            None,
            AddParent::Part {
                accepts_decal: true,
            },
        );
        labels(
            &ctx,
            Some("DeCaL"),
            AddParent::Part {
                accepts_decal: true,
            },
        );

        let matching = labels(
            &ctx,
            None,
            AddParent::Part {
                accepts_decal: true,
            },
        );
        assert!(matching.iter().any(|label| label == "Decal"));
        assert!(!matching.iter().any(|label| label == "Block"));

        let different_target = labels(&ctx, None, AddParent::StarterPack);
        assert!(different_target.iter().any(|label| label == "Block"));
        assert!(different_target.iter().any(|label| label == "Decal"));
    }

    #[test]
    fn starter_pack_add_keeps_space_and_paints_the_tool_icon() {
        let ctx = egui::Context::default();
        let texture = egui::TextureId::User(9);
        let icons = StudioTextures {
            tool_tex: texture,
            ..default()
        };
        let mut heights = Vec::new();
        let mut output = None;
        for parent in [AddParent::StarterPack, AddParent::Workspace] {
            output = Some(ctx.run_ui(egui::RawInput::default(), |ui| {
                let menu = ui.scope(|ui| draw_add_items(ui, parent, true, &icons));
                heights.push(menu.response.rect.height());
            }));
        }
        assert!(heights[0] >= 390.0);
        assert_eq!(heights[0], heights[1]);

        let output = output.unwrap();
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        assert!(primitives.iter().any(|primitive| {
            matches!(&primitive.primitive, egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == texture)
        }));
    }

    #[test]
    fn add_displays_the_full_list_and_enables_only_compatible_items() {
        let workspace = labels(&egui::Context::default(), None, AddParent::Workspace);
        let starter_pack = labels(&egui::Context::default(), None, AddParent::StarterPack);
        let tool = labels(&egui::Context::default(), None, AddParent::Tool);

        for labels in [&workspace, &starter_pack, &tool] {
            for item in ["Gameplay", "Tool", "Block", "Mesh", "Decal"] {
                assert!(labels.iter().any(|label| label == item), "{item} missing");
            }
        }
        let gameplay = starter_pack.iter().position(|label| label == "Gameplay").unwrap();
        let parts = starter_pack.iter().position(|label| label == "Parts").unwrap();
        assert!(gameplay < parts);

        let block = AddItem::Part(BrickShape::Block, false);
        assert!(AddParent::StarterPack.accepts(&AddItem::Tool));
        assert!(!AddParent::StarterPack.accepts(&block));
        assert!(!AddParent::StarterPack.accepts(&AddItem::Mesh));
        assert!(AddParent::Workspace.accepts(&block));
        assert!(AddParent::Tool.accepts(&block));
        assert!(!AddParent::Tool.accepts(&AddItem::Tool));
        assert!(!AddParent::Part { accepts_decal: false }.accepts(&AddItem::Decal));
    }
}
