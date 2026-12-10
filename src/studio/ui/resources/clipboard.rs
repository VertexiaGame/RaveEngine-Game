use bevy::prelude::*;
#[derive(Resource, Default)]
pub struct CopiedEntityBuffer {
    pub spawn_location: Option<crate::common::game::bricks::components::SpawnLocation>,
    pub transform: Option<Transform>,
    pub mesh: Option<Mesh3d>,
    pub mesh_asset: Option<crate::common::game::assets::components::Mesh>,
    pub sound_asset: Option<crate::common::game::assets::components::Sound>,
    pub texture_children: Vec<crate::common::game::bricks::data::TextureChildData>,
    pub texture: Option<crate::common::game::assets::components::Texture>,
    pub material: Option<
        MeshMaterial3d<
            bevy::pbr::ExtendedMaterial<
                StandardMaterial,
                crate::common::game::bricks::studs::ShadowOpacityExtension,
            >,
        >,
    >,
    pub studs_material: Option<
        MeshMaterial3d<
            bevy::pbr::ExtendedMaterial<
                StandardMaterial,
                crate::common::game::bricks::studs::StudsExtension,
            >,
        >,
    >,
    pub name: Option<String>,
    pub is_brick: bool,
    pub shape: crate::common::game::bricks::components::BrickShape,
    pub physics: Option<crate::common::game::bricks::components::BrickPhysics>,
    pub show_studs: bool,
    pub color: Option<Color>,
    pub brick_material: crate::common::game::bricks::components::BrickMaterial,
}
#[derive(Resource, Default)]
pub struct HierarchyDraggedEntity {
    pub entity: Option<Entity>,
}
