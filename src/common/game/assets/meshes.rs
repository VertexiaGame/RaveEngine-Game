use super::caches::*;
use super::images::decode_image_asset;
use super::meshdata::{LoadedMeshAsset, LoadedMeshData, mesh_bounds, normalize_mesh_data};
use crate::common::game::bricks::components::{Brick, BrickMeshKey};
use avian3d::prelude::{Collider, TrimeshFlags};
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use std::collections::HashSet;

pub(crate) struct PreparedMesh {
    pub loaded: LoadedMeshAsset,
    pub normalized: LoadedMeshData,
    pub meta: MeshAssetMeta,
    pub colliders: [Option<(Collider, Collider)>; 2],
}

impl PreparedMesh {
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let loaded = if bytes.starts_with(b"glTF") {
            super::meshdata::load_glb(bytes)?
        } else {
            let mesh = super::meshdata::load_obj(bytes)?;
            LoadedMeshAsset {
                size: mesh_bounds(&mesh),
                rotation: Quat::IDENTITY,
                mesh,
                base_color: [0.8, 0.8, 0.8, 1.0],
                texture_bytes: None,
                double_sided: true,
                alpha_mode: 0,
            }
        };
        let mut normalized = loaded.mesh.clone();
        normalize_mesh_data(&mut normalized);
        let meta = MeshAssetMeta {
            size_studs: (loaded.size / 0.28).max(Vec3::splat(0.001)),
            normalized_size_studs: (mesh_bounds(&normalized) / 0.28).max(Vec3::splat(0.001)),
            rotation: loaded.rotation,
        };
        let colliders = [
            build_mesh_colliders(&loaded.mesh),
            build_mesh_colliders(&normalized),
        ];
        Ok(Self {
            loaded,
            normalized,
            meta,
            colliders,
        })
    }
}

pub(crate) fn build_mesh_material(
    loaded: &LoadedMeshAsset,
    image_assets: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    let mut material = StandardMaterial {
        base_color: Color::linear_rgba(
            loaded.base_color[0],
            loaded.base_color[1],
            loaded.base_color[2],
            loaded.base_color[3],
        ),
        perceptual_roughness: 0.7,
        double_sided: loaded.double_sided,
        cull_mode: if loaded.double_sided {
            None
        } else {
            Some(bevy::render::render_resource::Face::Back)
        },
        ..default()
    };
    if let Some(texture_bytes) = &loaded.texture_bytes {
        if let Some(texture) = decode_image_asset(texture_bytes, image_assets) {
            material.base_color_texture = Some(texture);
        }
    }
    if loaded.base_color[3] < 1.0 {
        material.alpha_mode = AlphaMode::Blend;
    } else {
        match loaded.alpha_mode {
            1 => material.alpha_mode = AlphaMode::Mask(0.5),
            2 => material.alpha_mode = AlphaMode::Blend,
            _ => {}
        }
    }
    materials.add(material)
}

pub(crate) fn fetch_missing_meshes(
    meshes: Query<&super::components::Mesh>,
    cache: Res<MeshAssetCache>,
    mut pending: ResMut<PendingMeshFetches>,
    mut pool: ResMut<super::fetch::AssetFetchPool>,
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
    playtest_identity: Option<Res<crate::common::net::auth::PlaytestIdentity>>,
) {
    let user_ukey = current_user_ukey(auth_store, client_ukey).or_else(|| {
        playtest_identity
            .filter(|identity| !identity.ukey.is_empty())
            .map(|identity| identity.ukey.clone())
    });
    for mesh in &meshes {
        let asset_id = mesh.asset_id;
        if asset_id == 0 || pending.0.contains(&asset_id) {
            continue;
        }
        if cache.meta.contains_key(&asset_id) {
            continue;
        }
        pool.ensure_started();
        if pool.submit_kind(asset_id, super::fetch::AssetKind::Mesh, user_ukey.clone()) {
            pending.0.insert(asset_id);
        }
    }
}

#[derive(Component)]
pub(crate) struct AppliedMesh(super::components::Mesh);

#[derive(Component)]
pub(crate) struct PreserveMeshTransform(pub super::components::Mesh);

pub(crate) fn apply_cached_meshes(
    mut commands: Commands,
    cache: Res<MeshAssetCache>,
    meshes: Query<
        (
            Entity,
            Option<&super::components::Mesh>,
            Option<&AppliedMesh>,
            Option<&Mesh3d>,
            Option<&PreserveMeshTransform>,
            Has<Brick>,
        ),
        Or<(With<super::components::Mesh>, With<AppliedMesh>)>,
    >,
    mut transforms: Query<&mut Transform>,
) {
    for (entity, mesh_comp, applied, existing, preserve_transform, is_brick) in &meshes {
        let Some((mesh_comp, meta)) =
            mesh_comp.and_then(|mesh| Some((mesh, cache.meta.get(&mesh.asset_id)?)))
        else {
            if applied.is_some() {
                commands.entity(entity).remove::<(
                    AppliedMesh,
                    super::textures::AppliedSurfaceMaterial,
                    Mesh3d,
                    MeshMaterial3d<StandardMaterial>,
                    Aabb,
                )>();
                if is_brick {
                    if let Ok(mut transform) = transforms.get_mut(entity) {
                        transform.set_changed();
                    }
                    commands.entity(entity).remove::<BrickMeshKey>();
                }
            }
            continue;
        };
        let key = (mesh_comp.asset_id, mesh_comp.normalize);
        if let (Some(mesh), Some(material)) = (cache.meshes.get(&key), cache.materials.get(&key))
            && existing.is_none_or(|current| current.0 != *mesh)
        {
            commands
                .entity(entity)
                .insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
        }
        if applied.is_none_or(|current| current.0 != *mesh_comp) {
            commands.entity(entity).insert(AppliedMesh(*mesh_comp));
            if preserve_transform.is_none_or(|saved| saved.0 != *mesh_comp) {
                apply_mesh_natural_transform(entity, mesh_comp.normalize, meta, &mut transforms);
            }
            if preserve_transform.is_some() {
                commands.entity(entity).remove::<PreserveMeshTransform>();
            }
        }
    }
}

pub(crate) fn unload_unused_meshes(
    meshes: Query<&super::components::Mesh>,
    textures: Query<(&super::components::Texture, &ChildOf), Without<super::components::TexturePixels>>,
    bricks: Query<(), With<Brick>>,
    mut cache: ResMut<MeshAssetCache>,
    mut texture_cache: ResMut<MeshTextureCache>,
    playtest_backup: Option<Res<crate::studio::ui::resources::PlaytestBackup>>,
    mut active_meshes: Local<HashSet<u32>>,
    mut active_sidecars: Local<HashSet<u32>>,
) {
    active_meshes.clear();
    active_meshes.extend(meshes.iter().map(|mesh| mesh.asset_id));
    if let Some(backup) = playtest_backup {
        active_meshes.extend(backup.meshes.iter().map(|mesh| mesh.data.asset_id));
    }
    active_sidecars.clear();
    active_sidecars.extend(textures.iter().filter_map(|(texture, parent)| {
        (!texture.is_decal && (meshes.contains(parent.parent()) || bricks.contains(parent.parent())))
            .then_some(texture.asset_id)
    }));

    cache.meta.retain(|id, _| active_meshes.contains(id));
    cache.retain_scaled_colliders(&active_meshes);
    cache.meshes.retain(|(id, _), _| active_meshes.contains(id));
    cache
        .materials
        .retain(|(id, _), _| active_meshes.contains(id));
    cache
        .colliders
        .retain(|(id, _), _| active_meshes.contains(id));
    cache
        .dynamic_colliders
        .retain(|(id, _), _| active_meshes.contains(id));
    texture_cache
        .sidecars
        .retain(|id, _| active_sidecars.contains(id));
}

fn dynamic_hull_points(vertices: &[Vec3], size: Vec3) -> Vec<Vec3> {
    const MAX_POINTS: usize = 98;
    if vertices.len() <= MAX_POINTS {
        return vertices.to_vec();
    }

    let mut points = Vec::with_capacity(MAX_POINTS);
    let size = size.max(Vec3::splat(f32::EPSILON));
    for x in -2..=2 {
        for y in -2..=2 {
            for z in -2..=2 {
                let offset = IVec3::new(x, y, z);
                if offset.abs().max_element() != 2 {
                    continue;
                }
                let direction = offset.as_vec3() / size;
                let mut best = vertices[0];
                let mut score = best.dot(direction);
                for &point in &vertices[1..] {
                    let projection = point.dot(direction);
                    if projection > score {
                        best = point;
                        score = projection;
                    }
                }
                if !points.contains(&best) {
                    points.push(best);
                }
            }
        }
    }
    points
}

pub(crate) fn build_mesh_colliders(data: &LoadedMeshData) -> Option<(Collider, Collider)> {
    let vertices: Vec<Vec3> = data.positions.iter().map(|p| Vec3::from(*p)).collect();
    if vertices.is_empty() {
        return None;
    }
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for tri in data.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a < vertices.len() && b < vertices.len() && c < vertices.len() {
            let area = (vertices[b] - vertices[a]).cross(vertices[c] - vertices[a]);
            if area.length_squared() > 1e-12 {
                triangles.push([tri[0], tri[1], tri[2]]);
            }
        }
    }
    if triangles.is_empty() {
        return None;
    }
    let collider = Collider::try_trimesh_with_config(
        vertices,
        triangles,
        TrimeshFlags::MERGE_DUPLICATE_VERTICES,
    )
    .ok()?;
    let mesh = collider.shape().as_trimesh()?;
    let points = dynamic_hull_points(mesh.vertices(), mesh.local_aabb().extents());
    let dynamic_collider = Collider::convex_hull(points)
        .filter(|hull| {
            let volume = hull.shape().mass_properties(1.0).mass();
            volume.is_finite() && volume > 0.0
        })
        .unwrap_or_else(|| {
            let bounds = mesh.local_aabb();
            let size = bounds.extents().max(Vec3::splat(0.01));
            Collider::compound(vec![(
                bounds.center(),
                Quat::IDENTITY,
                Collider::cuboid(size.x, size.y, size.z),
            )])
        });
    Some((collider, dynamic_collider))
}

pub fn has_texture_child(world: &World, mesh_entity: Entity) -> bool {
    world.get::<Children>(mesh_entity).is_some_and(|children| {
        children
            .iter()
            .any(|c| world.get::<super::components::Texture>(c).is_some())
    })
}

pub fn ensure_texture_child(world: &World, commands: &mut Commands, mesh_entity: Entity) -> bool {
    if has_texture_child(world, mesh_entity) {
        return false;
    }
    commands.queue(move |world: &mut World| {
        if world.get_entity(mesh_entity).is_ok() {
            ensure_texture_child_world(world, mesh_entity);
        }
    });
    true
}

pub fn ensure_texture_child_world(world: &mut World, mesh_entity: Entity) -> bool {
    if has_texture_child(world, mesh_entity) {
        return false;
    }
    let asset_id = world
        .get::<super::components::Mesh>(mesh_entity)
        .map(|m| m.asset_id)
        .unwrap_or(0);
    let detached = world
        .get::<crate::scripting::ecs::DetachedInstance>(mesh_entity)
        .is_some();
    let mut texture = world.spawn((
        Name::new("Texture"),
        Transform::default(),
        super::components::Texture {
            asset_id,
            is_decal: false,
        },
        ChildOf(mesh_entity),
    ));
    let replicate = lightyear::prelude::Replicate::default();
    if detached {
        crate::scripting::userdata::instance::hierarchy::detach(texture, Some(replicate));
    } else {
        texture.insert(replicate);
    }
    true
}

pub fn follow_mesh_id_change(
    world: &mut World,
    mesh_entity: Entity,
    old_asset_id: u32,
    new_asset_id: u32,
) {
    if old_asset_id == new_asset_id {
        return;
    }
    let Some(children) = world.get::<Children>(mesh_entity).map(|c| c.to_vec()) else {
        return;
    };
    for child in children {
        let follows = world
            .get::<super::components::Texture>(child)
            .is_some_and(|texture| !texture.is_decal && texture.asset_id == old_asset_id);
        if follows && let Some(mut texture) = world.get_mut::<super::components::Texture>(child) {
            texture.asset_id = new_asset_id;
        }
    }
}

pub(crate) fn apply_mesh_natural_transform(
    entity: Entity,
    normalize: bool,
    meta: &MeshAssetMeta,
    transforms: &mut Query<&mut Transform>,
) {
    let Ok(mut transform) = transforms.get_mut(entity) else {
        return;
    };
    if normalize && transform.scale == Vec3::ONE {
        transform.scale = Vec3::splat(0.28);
    }
    if transform.rotation == Quat::IDENTITY && meta.rotation != Quat::IDENTITY {
        transform.rotation = meta.rotation;
    }
}
