use crate::common::game::assets::components::{Image as ImageAsset, ImageFace, Texture};
use crate::common::game::bricks::components::{Brick, BrickShape, BrickShapeComponent};
use crate::common::game::bricks::studs::{ShadowOpacityExtension, StudsAssets, StudsExtension};
use avian3d::prelude::CollisionLayers;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct BrickSpawnerCount {
    pub count: u32,
}

pub fn spawn_brick(
    commands: &mut Commands,
    _meshes: &mut Assets<Mesh>,
    _materials: &mut Assets<ExtendedMaterial<StandardMaterial, StudsExtension>>,
    _studs_assets: &StudsAssets,
    count: &mut BrickSpawnerCount,
    spawn_pos: Vec3,
    shape: BrickShape,
) -> Entity {
    let current_index = count.count;
    count.count += 1;

    let name_prefix = shape.default_name_prefix();

    commands
        .spawn((
            Transform::from_translation(spawn_pos),
            Brick,
            BrickShapeComponent { shape, disable_bevel: false },
            crate::common::game::bricks::components::BrickPhysics::default(),
            crate::common::game::bricks::components::BrickColor {
                color: Color::srgb(0.84, 0.24, 0.16),
            },
            crate::common::game::bricks::components::BrickMaterial::default(),
            CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
            Pickable::default(),
            Name::new(format!("{}{}", name_prefix, current_index)),
        ))
        .id()
}

#[derive(Clone, Debug)]
pub struct VisualChildData {
    pub entity: Entity,
    name: Name,
    asset: VisualChildAsset,
}

#[derive(Clone, Debug)]
enum VisualChildAsset {
    Texture(Texture),
    Image(ImageAsset, Transform),
    Detector(crate::common::game::detectors::ClickDetector),
}

#[derive(Clone, Debug)]
pub struct BrickData {
    pub detectors: Vec<crate::common::core::vrtx::VrtxDetector>,
    pub(crate) detector: Option<crate::common::game::detectors::ClickDetector>,
    pub server_script: Option<crate::common::core::vrtx::VrtxScript>,
    pub tool: Option<crate::common::game::tools::Tool>,
    pub owned_children: Vec<(Entity, BrickData)>,
    pub global_transform: Option<GlobalTransform>,
    pub spawn_location: Option<crate::common::game::bricks::components::SpawnLocation>,
    pub transform: Transform,
    pub name: String,
    pub is_brick: bool,
    pub shape: BrickShape,
    pub disable_bevel: bool,
    pub mesh: Option<Mesh3d>,
    pub mesh_asset: Option<crate::common::game::assets::components::Mesh>,
    pub texture: Option<Texture>,
    pub image: Option<ImageAsset>,
    pub visual_children: Vec<VisualChildData>,
    pub sound_asset: Option<crate::common::game::assets::components::Sound>,
    pub standard_material:
        Option<MeshMaterial3d<ExtendedMaterial<StandardMaterial, ShadowOpacityExtension>>>,
    pub studs_material: Option<MeshMaterial3d<ExtendedMaterial<StandardMaterial, StudsExtension>>>,
    pub parent: Option<Entity>,
    pub physics: Option<crate::common::game::bricks::components::BrickPhysics>,
    pub studs: bool,
    pub color: Option<Color>,
    pub material: crate::common::game::bricks::components::BrickMaterial,
}

impl BrickData {
    pub(crate) fn snapshot_detectors(&self) -> Vec<crate::common::core::vrtx::VrtxDetector> {
        self.visual_children.iter().filter_map(|child| {
            let VisualChildAsset::Detector(settings) = &child.asset else { return None };
            Some(crate::common::core::vrtx::VrtxDetector {
                name: child.name.to_string(),
                settings: settings.clone(),
            })
        }).collect()
    }

    pub(crate) fn retain_detector_children(&mut self) {
        self.visual_children.retain(|child| matches!(child.asset, VisualChildAsset::Detector(_)));
    }

    pub(crate) fn detector(name: &str, settings: crate::common::game::detectors::ClickDetector, parent: Option<Entity>) -> Self {
        Self { detector: Some(settings), ..Self::object(name, parent) }
    }

    pub(crate) fn tool_script(name: &Name, script: &crate::scripting::ecs::ServerScript, parent: Option<Entity>) -> Self {
        Self {
            server_script: Some(crate::common::core::vrtx::VrtxScript {
                name: name.to_string(), script_type: 0, code: script.code.clone(), enabled: script.enabled, parent_name: None,
            }),
            ..Self::object(name.to_string(), parent)
        }
    }

    pub(crate) fn texture(parent: Entity) -> Self {
        Self {
            texture: Some(Texture { asset_id: 0, is_decal: true }),
            ..Self::object("Texture", Some(parent))
        }
    }

    pub(crate) fn decal(parent: Entity) -> Self {
        Self {
            image: Some(ImageAsset { asset_id: 0, face: Some(ImageFace::Front) }),
            ..Self::object("Decal", Some(parent))
        }
    }

    pub(crate) fn object(name: impl Into<String>, parent: Option<Entity>) -> Self {
        Self {
            detector: None,
            detectors: Vec::new(),
            server_script: None,
            tool: None,
            owned_children: Vec::new(),
            global_transform: None,
            spawn_location: None,
            transform: Transform::IDENTITY,
            name: name.into(),
            is_brick: false,
            shape: BrickShape::Block,
            disable_bevel: false,
            mesh: None,
            mesh_asset: None,
            texture: None,
            image: None,
            visual_children: Vec::new(),
            sound_asset: None,
            standard_material: None,
            studs_material: None,
            parent,
            physics: None,
            studs: false,
            color: None,
            material: Default::default(),
        }
    }

    pub fn export_transform(&self) -> Transform {
        if self.spawn_location.is_some() && self.parent.is_some() {
            if let Some(global) = self.global_transform {
                return global.compute_transform();
            }
        }
        self.transform
    }

    pub fn remap(&mut self, old: Entity, new: Entity) {
        for (entity, data) in &mut self.owned_children {
            if *entity == old {
                *entity = new;
            }
            data.remap(old, new);
        }
        if let Some(p) = &mut self.parent {
            if *p == old {
                *p = new;
            }
        }
        for child in &mut self.visual_children {
            if child.entity == old {
                child.entity = new;
            }
        }
    }
}

pub fn spawn_from_data(commands: &mut Commands, data: &BrickData) -> Entity {
    spawn_from_data_with_children(commands, data, |_, _| {})
}

pub(crate) fn spawn_from_data_with_children(
    commands: &mut Commands,
    data: &BrickData,
    mut child_spawned: impl FnMut(Entity, Entity),
) -> Entity {
    spawn_tree(commands, data, data.parent, false, &mut child_spawned)
}

fn spawn_tree(
    commands: &mut Commands,
    data: &BrickData,
    parent: Option<Entity>,
    owned_geometry: bool,
    child_spawned: &mut impl FnMut(Entity, Entity),
) -> Entity {
    let mut spawned = commands.spawn(Name::new(data.name.clone()));
    if let Some(detector) = &data.detector {
        spawned.insert(detector.clone());
    }
    if let Some(script) = &data.server_script {
        use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
        match script.script_type {
            0 => spawned.insert(ServerScript { code: script.code.clone(), enabled: script.enabled, ..default() }),
            1 => spawned.insert(LocalScript { code: script.code.clone(), enabled: script.enabled, ..default() }),
            _ => spawned.insert(ModuleScript { code: script.code.clone() }),
        };
    } else {
        spawned.insert((data.transform, Pickable::default()));
    }
    if let Some(tool) = data.tool {
        spawned.insert(tool);
    }
    if let Some(spawn_location) = data.spawn_location {
        spawned.insert(spawn_location);
    }
    if data.is_brick {
        spawned.insert((
            Brick,
            BrickShapeComponent { shape: data.shape, disable_bevel: data.disable_bevel },
            crate::common::game::bricks::components::BrickColor {
                color: data.color.unwrap_or(Color::srgb(0.84, 0.24, 0.16)),
            },
            crate::common::game::bricks::components::BrickStuds {
                enabled: data.studs,
            },
            data.material,
        ));
    }
    if let Some(ref m) = data.mesh {
        spawned.insert(m.clone());
    }
    if let Some(ref mesh_asset) = data.mesh_asset {
        spawned.insert(*mesh_asset);
        if owned_geometry {
            spawned.insert(crate::common::game::assets::meshes::PreserveMeshTransform(*mesh_asset));
        }
    }
    if let Some(texture) = data.texture {
        spawned.insert(texture);
    }
    if let Some(image) = data.image {
        spawned.insert((image, Visibility::Inherited));
    }
    if let Some(ref sound_asset) = data.sound_asset {
        spawned.insert(*sound_asset);
    }
    if let Some(ref mat) = data.standard_material {
        spawned.insert(mat.clone());
    }
    if let Some(ref studs_mat) = data.studs_material {
        spawned.insert(studs_mat.clone());
    }
    if let Some(phys) = data.physics {
        spawned.insert(phys);
        let layers = if phys.player_can_collide {
            CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF)
        } else {
            CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD)
        };
        spawned.insert(layers);
    } else if data.is_brick {
        spawned.insert(crate::common::game::bricks::components::BrickPhysics::default());
        spawned.insert(CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF));
    }
    let new_entity = spawned.id();
    crate::common::core::vrtx::VrtxDetector::spawn_all(&data.detectors, commands, new_entity, false);
    for child in &data.visual_children {
        let mut spawned = commands.spawn((child.name.clone(), ChildOf(new_entity)));
        match &child.asset {
            VisualChildAsset::Texture(texture) => {
                spawned.insert(*texture);
            }
            VisualChildAsset::Image(image, transform) => {
                spawned.insert((*image, *transform, Pickable::default(), Visibility::Inherited));
            }
            VisualChildAsset::Detector(detector) => {
                spawned.insert(detector.clone());
            }
        }
        child_spawned(child.entity, spawned.id());
    }
    for (old, child) in &data.owned_children {
        let entity = spawn_tree(commands, child, Some(new_entity), true, child_spawned);
        child_spawned(*old, entity);
    }
    if let Some(parent) = parent {
        if let Ok(mut p_cmd) = commands.get_entity(parent) {
            p_cmd.add_child(new_entity);
        }
    }
    new_entity
}

pub(crate) fn capture_tool_tree(
    entity: Entity,
    settings: crate::common::game::tools::Tool,
    hierarchy: &Query<&Children>,
    capture: impl Fn(Entity) -> Option<BrickData>,
) -> Option<BrickData> {
    let mut data = capture(entity)?;
    data.tool = Some(settings);
    let mut queue = vec![(entity, &mut data)];
    while let Some((parent, parent_data)) = queue.pop() {
        if let Ok(children) = hierarchy.get(parent) {
            parent_data.owned_children = children.iter()
                .filter(|&child| !parent_data.visual_children.iter().any(|visual| visual.entity == child))
                .filter_map(|child| capture(child).map(|data| (child, data)))
                .collect();
            queue.extend(parent_data.owned_children.iter_mut().map(|(child, data)| (*child, data)));
        }
    }
    Some(data)
}

pub(crate) fn capture_brick_data(
    entity: Entity,
    query: &Query<
        (
            Entity,
            &mut Transform,
            &Name,
            Option<&ChildOf>,
            Option<&Children>,
            Option<&Brick>,
            Option<&mut BrickShapeComponent>,
            &GlobalTransform,
            Option<&Mesh3d>,
            Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, ShadowOpacityExtension>>>,
            Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, StudsExtension>>>,
            Option<&mut crate::common::game::bricks::components::BrickPhysics>,
        ),
        Without<Camera3d>,
    >,
    studs_query: &Query<&crate::common::game::bricks::components::BrickStuds>,
    brick_colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    brick_materials: &Query<&crate::common::game::bricks::components::BrickMaterial>,
    mesh_assets: &Query<&crate::common::game::assets::components::Mesh>,
    sound_assets: &Query<&crate::common::game::assets::components::Sound>,
    texture_assets: &Query<&Texture>,
    image_asset: impl Fn(Entity) -> Option<ImageAsset>,
    spawn_locations: &Query<&crate::common::game::bricks::components::SpawnLocation>,
    detectors: &Query<&crate::common::game::detectors::ClickDetector>,
) -> Option<BrickData> {
    if let Ok((
        _,
        transform,
        name,
        child_of_opt,
        children,
        brick_opt,
        shape_opt,
        global,
        mesh_opt,
        mat_opt,
        studs_mat_opt,
        phys_opt,
    )) = query.get(entity)
    {
        let is_brick = brick_opt.is_some();
        let shape = shape_opt
            .as_ref()
            .map(|s| s.shape)
            .unwrap_or(BrickShape::Block);
        Some(BrickData {
            detector: detectors.get(entity).ok().cloned(),
            detectors: Vec::new(),
            server_script: None,
            tool: None,
            owned_children: Vec::new(),
            global_transform: Some(*global),
            spawn_location: spawn_locations.get(entity).ok().copied(),
            transform: *transform,
            name: name.to_string(),
            is_brick,
            shape,
            disable_bevel: shape_opt.is_some_and(|shape| shape.disable_bevel),
            mesh: mesh_opt.cloned(),
            mesh_asset: mesh_assets.get(entity).ok().copied(),
            sound_asset: sound_assets.get(entity).ok().copied(),
            texture: texture_assets.get(entity).ok().copied(),
            image: image_asset(entity),
            visual_children: children
                .into_iter()
                .flat_map(Children::iter)
                .filter_map(|entity| {
                    let (_, transform, name, ..) = query.get(entity).ok()?;
                    let asset = if let Some(image) = image_asset(entity) {
                        VisualChildAsset::Image(image, *transform)
                    } else if let Ok(detector) = detectors.get(entity) {
                        VisualChildAsset::Detector(detector.clone())
                    } else {
                        VisualChildAsset::Texture(*texture_assets.get(entity).ok()?)
                    };
                    Some(VisualChildData { entity, name: name.clone(), asset })
                })
                .collect(),
            standard_material: mat_opt.cloned(),
            studs_material: studs_mat_opt.cloned(),
            parent: child_of_opt.map(|co| co.parent()),
            physics: phys_opt.cloned(),
            studs: studs_query.get(entity).map(|s| s.enabled).unwrap_or(true),
            color: brick_colors.get(entity).ok().map(|bc| bc.color),
            material: brick_materials
                .get(entity)
                .copied()
                .unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic),
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use std::sync::{Arc, Mutex};

    #[test]
    fn capture_and_spawn_preserve_mesh_assets() {
        let mut app = App::new();
        let entity = app
            .world_mut()
            .spawn((
                Transform::from_xyz(1.0, 2.0, 3.0),
                Name::new("TestMesh"),
                crate::common::game::assets::components::Mesh {
                    asset_id: 7,
                    normalize: true,
                },
                crate::common::game::bricks::components::BrickPhysics {
                    enabled: true,
                    bounciness: 0.5,
                    player_can_collide: true,
                    friction: 0.2,
                    gravity_scale: 1.0,
                    mass: 2.0,
                },
            ))
            .id();

        let captured: Arc<Mutex<Option<BrickData>>> = Arc::new(Mutex::new(None));
        let sink = captured.clone();
        app.world_mut().run_system_once(
            move |query: Query<
                '_,
                '_,
                (
                    Entity,
                    &mut Transform,
                    &Name,
                    Option<&ChildOf>,
                    Option<&Children>,
                    Option<&Brick>,
                    Option<&mut BrickShapeComponent>,
                    &GlobalTransform,
                    Option<&Mesh3d>,
                    Option<&MeshMaterial3d<bevy::pbr::ExtendedMaterial<StandardMaterial, crate::common::game::bricks::studs::ShadowOpacityExtension>>>,
                    Option<&MeshMaterial3d<bevy::pbr::ExtendedMaterial<StandardMaterial, crate::common::game::bricks::studs::StudsExtension>>>,
                    Option<&mut crate::common::game::bricks::components::BrickPhysics>,
                ),
                Without<Camera3d>,
            >,
                  studs_query: Query<&crate::common::game::bricks::components::BrickStuds>,
                  brick_colors: Query<&mut crate::common::game::bricks::components::BrickColor>,
                  brick_materials: Query<&crate::common::game::bricks::components::BrickMaterial>,
                  mesh_assets: Query<&crate::common::game::assets::components::Mesh>,
                  sound_assets: Query<&crate::common::game::assets::components::Sound>,
                  texture_assets: Query<&Texture>,
                  spawn_locations: Query<&crate::common::game::bricks::components::SpawnLocation>,
                  detectors: Query<&crate::common::game::detectors::ClickDetector>| {
                *sink.lock().unwrap() = capture_brick_data(entity, &query, &studs_query, &brick_colors, &brick_materials, &mesh_assets, &sound_assets, &texture_assets, |_| None, &spawn_locations, &detectors);
            },
        ).unwrap();

        let data = captured
            .lock()
            .unwrap()
            .take()
            .expect("mesh entity should be capturable");
        assert_eq!(
            data.mesh_asset,
            Some(crate::common::game::assets::components::Mesh {
                asset_id: 7,
                normalize: true
            })
        );

        let restored = app
            .world_mut()
            .run_system_once(move |mut commands: Commands| spawn_from_data(&mut commands, &data))
            .unwrap();
        app.world_mut().flush();

        let mesh_asset = app
            .world_mut()
            .get::<crate::common::game::assets::components::Mesh>(restored)
            .copied();
        assert_eq!(
            mesh_asset,
            Some(crate::common::game::assets::components::Mesh {
                asset_id: 7,
                normalize: true
            })
        );
        let transform = app.world_mut().get::<Transform>(restored).unwrap();
        assert_eq!(*transform, Transform::from_xyz(1.0, 2.0, 3.0));
    }
}
