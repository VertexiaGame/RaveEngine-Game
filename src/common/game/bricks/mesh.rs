use super::components;
use super::material::BrickMaterialCache;
use crate::common::core::performance::{GraphicsSettings, ViewDistance};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{ExtendedMaterial, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use std::sync::OnceLock;

pub(crate) const BLOCK_HALF_EXTENTS: [f32; 3] = [2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28];

pub(crate) const BRICK_UV_WORLD_SIZE: f32 = 0.84;

pub fn add_box_uvs(mesh: &mut Mesh, scale: Vec3) {
    let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x3(values)) => values.clone(),
        _ => return,
    };
    let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x3(values)) => values.clone(),
        _ => return,
    };
    let scale = Vec3::new(
        if scale.x.is_finite() { scale.x } else { 1.0 },
        if scale.y.is_finite() { scale.y } else { 1.0 },
        if scale.z.is_finite() { scale.z } else { 1.0 },
    );
    let uvs = positions
        .iter()
        .zip(normals.iter())
        .map(|(p, n)| {
            let wp = Vec3::new(p[0] * scale.x, p[1] * scale.y, p[2] * scale.z);
            let an = Vec3::new(n[0].abs(), n[1].abs(), n[2].abs());
            let uv = if an.x >= an.y && an.x >= an.z {
                Vec2::new(wp.z, wp.y)
            } else if an.y >= an.x && an.y >= an.z {
                Vec2::new(wp.x, wp.z)
            } else {
                Vec2::new(wp.x, wp.y)
            } / BRICK_UV_WORLD_SIZE;
            uv.to_array()
        })
        .collect::<Vec<[f32; 2]>>();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    let _ = mesh.generate_tangents();
}

pub fn sphere_brick_mesh() -> Mesh {
    sphere_mesh_for_scale(Vec3::ONE, 16)
}

fn sphere_mesh_for_scale(scale: Vec3, segments: u32) -> Mesh {
    const RADIUS: f32 = 0.28;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut surface_uvs = Vec::new();
    let mut stud_uvs = Vec::new();
    let mut indices = Vec::new();

    for (axis, tangent) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
        for normal in [axis, -axis] {
            let bitangent = normal.cross(tangent);
            let arc = std::f32::consts::FRAC_PI_2 * RADIUS;
            let span = |axis: Vec3| {
                let center_radius = (scale * normal).length();
                let edge_radius = (scale * axis).length();
                arc * (center_radius.hypot(edge_radius) / std::f32::consts::SQRT_2)
            };
            let size = Vec2::new(span(tangent), span(bitangent));
            let stud_count = (size / 0.28).round().max(Vec2::ONE);
            let first = positions.len() as u32;
            for y in 0..=segments {
                for x in 0..=segments {
                    let uv = Vec2::new(x as f32, y as f32) / segments as f32;
                    let angles = (uv - Vec2::splat(0.5)) * std::f32::consts::FRAC_PI_2;
                    let direction =
                        (normal + tangent * angles.x.tan() + bitangent * angles.y.tan())
                            .normalize();
                    positions.push((direction * RADIUS).to_array());
                    normals.push(direction.to_array());
                    surface_uvs.push((uv * size / BRICK_UV_WORLD_SIZE).to_array());
                    stud_uvs.push((uv * stud_count).to_array());
                    if x < segments && y < segments {
                        let a = first + y * (segments + 1) + x;
                        let b = a + segments + 1;
                        indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
                    }
                }
            }
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, surface_uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, stud_uvs);
    mesh.insert_indices(Indices::U32(indices));
    let _ = mesh.generate_tangents();
    mesh
}

pub(crate) const BLOCK_EDGE_RADIUS: f32 = 0.04 * 0.28;

pub(crate) const BLOCK_EDGE_SEGMENTS: usize = 2;

pub(crate) const CYLINDER_RADIUS: f32 = 1.0 * 0.28;

pub(crate) const CYLINDER_HALF_HEIGHT: f32 = 2.0 * 0.28;

pub fn wedge_hull_points() -> Vec<Vec3> {
    let hx = BLOCK_HALF_EXTENTS[0];
    let hy = BLOCK_HALF_EXTENTS[1];
    let hz = BLOCK_HALF_EXTENTS[2];
    vec![
        Vec3::new(-hx, hy, hz),
        Vec3::new(hx, hy, hz),
        Vec3::new(-hx, -hy, hz),
        Vec3::new(hx, -hy, hz),
        Vec3::new(-hx, -hy, -hz),
        Vec3::new(hx, -hy, -hz),
    ]
}

pub fn corner_wedge_hull_points() -> Vec<Vec3> {
    let hx = BLOCK_HALF_EXTENTS[0];
    let hy = BLOCK_HALF_EXTENTS[1];
    let hz = BLOCK_HALF_EXTENTS[2];
    vec![
        Vec3::new(hx, hy, -hz),
        Vec3::new(hx, -hy, hz),
        Vec3::new(hx, -hy, -hz),
        Vec3::new(-hx, -hy, hz),
        Vec3::new(-hx, -hy, -hz),
    ]
}

pub const CYLINDER_HULL_SIDES: usize = 96;

pub fn cylinder_hull_points() -> Vec<Vec3> {
    let mut points = Vec::with_capacity(CYLINDER_HULL_SIDES * 2);
    for i in 0..CYLINDER_HULL_SIDES {
        let theta = i as f32 / CYLINDER_HULL_SIDES as f32 * std::f32::consts::TAU;
        let (dy, dz) = (
            CYLINDER_RADIUS * theta.cos(),
            CYLINDER_RADIUS * theta.sin(),
        );
        points.push(Vec3::new(-CYLINDER_HALF_HEIGHT, dy, dz));
        points.push(Vec3::new(CYLINDER_HALF_HEIGHT, dy, dz));
    }
    points
}

pub fn brick_collider_for_shape(shape: components::BrickShape) -> avian3d::prelude::Collider {
    use avian3d::prelude::Collider;
    match shape {
        components::BrickShape::Block => {
            Collider::cuboid(4.0 * 0.28, 1.0 * 0.28, 2.0 * 0.28)
        }
        components::BrickShape::Sphere => Collider::sphere(1.0 * 0.28),
        components::BrickShape::Cylinder => {
            static CYLINDER_COLLIDER: OnceLock<Collider> = OnceLock::new();
            CYLINDER_COLLIDER
                .get_or_init(|| {
                    Collider::convex_hull(cylinder_hull_points())
                        .expect("cylinder hull points form a convex polyhedron")
                })
                .clone()
        }
        components::BrickShape::Wedge => Collider::convex_hull(wedge_hull_points())
            .unwrap_or_else(|| Collider::cuboid(4.0 * 0.28, 1.0 * 0.28, 2.0 * 0.28)),
        components::BrickShape::CornerWedge => {
            Collider::convex_hull(corner_wedge_hull_points())
                .unwrap_or_else(|| Collider::cuboid(4.0 * 0.28, 1.0 * 0.28, 2.0 * 0.28))
        }
    }
}

pub fn brick_bounding_half_extents(shape: components::BrickShape) -> Vec3 {
    match shape {
        components::BrickShape::Block
        | components::BrickShape::Wedge
        | components::BrickShape::CornerWedge => {
            Vec3::new(2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28)
        }
        components::BrickShape::Sphere => Vec3::splat(1.0 * 0.28),
        components::BrickShape::Cylinder => Vec3::new(2.0 * 0.28, 1.0 * 0.28, 1.0 * 0.28),
    }
}

pub fn cylinder_brick_mesh() -> Mesh {
    let mut mesh: Mesh = Cylinder::new(CYLINDER_RADIUS, CYLINDER_HALF_HEIGHT * 2.0).into();
    if let Some(positions) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        if let bevy::render::mesh::VertexAttributeValues::Float32x3(values) = positions {
            for p in values.iter_mut() {
                let (x, y, z) = (p[0], p[1], p[2]);
                p[0] = -y;
                p[1] = x;
                p[2] = z;
            }
        }
    }
    if let Some(normals) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        if let bevy::render::mesh::VertexAttributeValues::Float32x3(values) = normals {
            for n in values.iter_mut() {
                let (x, y, z) = (n[0], n[1], n[2]);
                n[0] = -y;
                n[1] = x;
                n[2] = z;
            }
        }
    }
    let _ = mesh.generate_tangents();
    mesh
}

pub(crate) fn push_flat_quad(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    indices: &mut Vec<u32>,
    quad: [Vec3; 4],
) {
    let edge_a = quad[1] - quad[0];
    let edge_b = quad[2] - quad[0];
    let normal = edge_a.cross(edge_b).normalize_or_zero();
    let base = positions.len() as u32;
    for v in quad {
        positions.push(v.to_array());
        normals.push(normal.to_array());
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

pub(crate) fn push_flat_tri(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    indices: &mut Vec<u32>,
    tri: [Vec3; 3],
) {
    let edge_a = tri[1] - tri[0];
    let edge_b = tri[2] - tri[0];
    let normal = edge_a.cross(edge_b).normalize_or_zero();
    let base = positions.len() as u32;
    for v in tri {
        positions.push(v.to_array());
        normals.push(normal.to_array());
    }
    indices.extend_from_slice(&[base, base + 1, base + 2]);
}

pub fn wedge_brick_mesh() -> Mesh {
    wedge_mesh_for_scale(Vec3::ONE)
}

fn wedge_mesh_for_scale(scale: Vec3) -> Mesh {
    let hx = BLOCK_HALF_EXTENTS[0];
    let hy = BLOCK_HALF_EXTENTS[1];
    let hz = BLOCK_HALF_EXTENTS[2];
    let top_back_left = Vec3::new(-hx, hy, hz);
    let top_back_right = Vec3::new(hx, hy, hz);
    let bottom_back_left = Vec3::new(-hx, -hy, hz);
    let bottom_back_right = Vec3::new(hx, -hy, hz);
    let bottom_front_left = Vec3::new(-hx, -hy, -hz);
    let bottom_front_right = Vec3::new(hx, -hy, -hz);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(24);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(24);
    let mut indices: Vec<u32> = Vec::with_capacity(24);
    push_flat_quad(
        &mut positions,
        &mut normals,
        &mut indices,
        [
            bottom_back_left,
            bottom_front_left,
            bottom_front_right,
            bottom_back_right,
        ],
    );
    push_flat_quad(
        &mut positions,
        &mut normals,
        &mut indices,
        [
            top_back_left,
            bottom_back_left,
            bottom_back_right,
            top_back_right,
        ],
    );
    push_flat_tri(
        &mut positions,
        &mut normals,
        &mut indices,
        [top_back_left, bottom_front_left, bottom_back_left],
    );
    push_flat_tri(
        &mut positions,
        &mut normals,
        &mut indices,
        [top_back_right, bottom_back_right, bottom_front_right],
    );
    push_flat_quad(
        &mut positions,
        &mut normals,
        &mut indices,
        [
            top_back_left,
            top_back_right,
            bottom_front_right,
            bottom_front_left,
        ],
    );
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    add_planar_face_uvs(&mut mesh, scale);
    mesh
}

pub fn corner_wedge_brick_mesh() -> Mesh {
    corner_wedge_mesh_for_scale(Vec3::ONE)
}

fn corner_wedge_mesh_for_scale(scale: Vec3) -> Mesh {
    let hx = BLOCK_HALF_EXTENTS[0];
    let hy = BLOCK_HALF_EXTENTS[1];
    let hz = BLOCK_HALF_EXTENTS[2];
    let apex = Vec3::new(hx, hy, -hz);
    let back_right = Vec3::new(hx, -hy, hz);
    let front_right = Vec3::new(hx, -hy, -hz);
    let back_left = Vec3::new(-hx, -hy, hz);
    let front_left = Vec3::new(-hx, -hy, -hz);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(18);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(18);
    let mut indices: Vec<u32> = Vec::with_capacity(18);
    push_flat_quad(
        &mut positions,
        &mut normals,
        &mut indices,
        [back_right, back_left, front_left, front_right],
    );
    push_flat_tri(
        &mut positions,
        &mut normals,
        &mut indices,
        [apex, back_right, front_right],
    );
    push_flat_tri(
        &mut positions,
        &mut normals,
        &mut indices,
        [apex, front_right, front_left],
    );
    push_flat_tri(
        &mut positions,
        &mut normals,
        &mut indices,
        [apex, back_left, back_right],
    );
    push_flat_tri(
        &mut positions,
        &mut normals,
        &mut indices,
        [apex, front_left, back_left],
    );
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    add_planar_face_uvs(&mut mesh, scale);
    mesh
}

fn add_planar_face_uvs(mesh: &mut Mesh, scale: Vec3) {
    use bevy::render::mesh::VertexAttributeValues::Float32x3;

    let (Some(Float32x3(positions)), Some(Float32x3(normals))) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
    ) else {
        return;
    };
    let uvs = positions
        .iter()
        .zip(normals)
        .map(|(&position, &normal)| {
            let position = Vec3::from_array(position) * scale;
            let normal = (Vec3::from_array(normal) / scale).normalize();
            let axis = if normal.x.abs() > normal.z.abs() {
                Vec3::Z
            } else {
                Vec3::X
            };
            let tangent = (axis - normal * axis.dot(normal)).normalize();
            let bitangent = tangent.cross(normal);
            (Vec2::new(position.dot(tangent), position.dot(bitangent)) / BRICK_UV_WORLD_SIZE)
                .to_array()
        })
        .collect::<Vec<_>>();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    let _ = mesh.generate_tangents();
}

pub fn sanitize_brick_scale(scale: Vec3) -> Vec3 {
    if !scale.is_finite() {
        Vec3::ONE
    } else {
        scale.clamp(Vec3::splat(0.01), Vec3::splat(1000.0))
    }
}

pub fn brick_scale_key(scale: Vec3) -> [u32; 3] {
    let scale = sanitize_brick_scale(scale);
    let quantize = |v: f32| (v * 100.0).round().to_bits();
    [quantize(scale.x), quantize(scale.y), quantize(scale.z)]
}

pub fn block_brick_mesh(scale: Vec3) -> Mesh {
    block_mesh_for_scale(scale, BLOCK_EDGE_SEGMENTS)
}

fn block_mesh_for_scale(scale: Vec3, segments: usize) -> Mesh {
    let h = BLOCK_HALF_EXTENTS;
    let sanitized = sanitize_brick_scale(scale);
    if segments == 0 {
        let mut mesh = Mesh::from(Cuboid {
            half_size: Vec3::from_array(h),
        });
        add_box_uvs(&mut mesh, sanitized);
        return mesh;
    }

    let s = [sanitized.x, sanitized.y, sanitized.z];
    let r = [
        (BLOCK_EDGE_RADIUS / s[0]).min(h[0]),
        (BLOCK_EDGE_RADIUS / s[1]).min(h[1]),
        (BLOCK_EDGE_RADIUS / s[2]).min(h[2]),
    ];
    let inner = [h[0] - r[0], h[1] - r[1], h[2] - r[2]];

    let mut sin_t = [0.0f32; BLOCK_EDGE_SEGMENTS + 1];
    let mut cos_t = [0.0f32; BLOCK_EDGE_SEGMENTS + 1];
    for t in 0..=segments {
        let theta = t as f32 / segments as f32 * std::f32::consts::FRAC_PI_2;
        sin_t[t] = theta.sin();
        cos_t[t] = theta.cos();
    }

    let expected_vertices = 6 * 4 + 12 * 2 * (segments + 1) + 8 * (segments + 1) * (segments + 1);
    let expected_indices = 6 * 6 + 12 * segments * 6 + 8 * (segments * segments * 6 - segments * 3);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(expected_vertices);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(expected_vertices);
    let mut indices: Vec<u32> = Vec::with_capacity(expected_indices);

    let push_quad = |positions: &mut Vec<[f32; 3]>,
                     normals: &mut Vec<[f32; 3]>,
                     indices: &mut Vec<u32>,
                     corners: [[f32; 3]; 4],
                     normal: [f32; 3]| {
        let base = positions.len() as u32;
        positions.extend_from_slice(&corners);
        normals.extend_from_slice(&[normal; 4]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    for axis in 0..3usize {
        let u_axis = (axis + 1) % 3;
        let v_axis = (axis + 2) % 3;
        for sign in [-1.0f32, 1.0f32] {
            let (u_axis, v_axis) = if sign > 0.0 {
                (u_axis, v_axis)
            } else {
                (v_axis, u_axis)
            };
            let mut corners = [[0.0f32; 3]; 4];
            for (corner, (su, sv)) in
                corners
                    .iter_mut()
                    .zip([(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)])
            {
                let mut p = [0.0f32; 3];
                p[axis] = sign * (inner[axis] + r[axis]);
                p[u_axis] = su * inner[u_axis];
                p[v_axis] = sv * inner[v_axis];
                *corner = p;
            }
            let mut normal = [0.0f32; 3];
            normal[axis] = sign;
            push_quad(&mut positions, &mut normals, &mut indices, corners, normal);
        }
    }

    for a in 0..3usize {
        let b = (a + 1) % 3;
        let k = (a + 2) % 3;
        for da in [-1.0f32, 1.0f32] {
            for db in [-1.0f32, 1.0f32] {
                let base = positions.len() as u32;
                for t in 0..=segments {
                    let mut normal = [0.0f32; 3];
                    normal[a] = da * r[b] * cos_t[t];
                    normal[b] = db * r[a] * sin_t[t];
                    let normal_len =
                        (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
                            .sqrt();
                    normal[0] /= normal_len;
                    normal[1] /= normal_len;
                    normal[2] /= normal_len;
                    for ksign in [-1.0f32, 1.0f32] {
                        let mut p = [0.0f32; 3];
                        p[a] = da * (inner[a] + r[a] * cos_t[t]);
                        p[b] = db * (inner[b] + r[b] * sin_t[t]);
                        p[k] = ksign * inner[k];
                        positions.push(p);
                        normals.push(normal);
                    }
                }
                let swap_k = da * db < 0.0;
                for t in 0..segments {
                    let low0 = base + (t * 2) as u32;
                    let low1 = base + ((t + 1) * 2) as u32;
                    let high0 = low0 + 1;
                    let high1 = low1 + 1;
                    if swap_k {
                        indices.extend_from_slice(&[high0, high1, low1, high0, low1, low0]);
                    } else {
                        indices.extend_from_slice(&[low0, low1, high1, low0, high1, high0]);
                    }
                }
            }
        }
    }

    for sx in [-1.0f32, 1.0f32] {
        for sy in [-1.0f32, 1.0f32] {
            for sz in [-1.0f32, 1.0f32] {
                let base = positions.len() as u32;
                for i in 0..=segments {
                    for j in 0..=segments {
                        let n = [sin_t[j] * cos_t[i], sin_t[j] * sin_t[i], cos_t[j]];
                        let p = [
                            sx * (inner[0] + r[0] * n[0]),
                            sy * (inner[1] + r[1] * n[1]),
                            sz * (inner[2] + r[2] * n[2]),
                        ];
                        positions.push(p);
                        let normal = [n[0] / r[0], n[1] / r[1], n[2] / r[2]];
                        let normal_len =
                            (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
                                .sqrt();
                        normals.push([
                            sx * normal[0] / normal_len,
                            sy * normal[1] / normal_len,
                            sz * normal[2] / normal_len,
                        ]);
                    }
                }
                let flip = sx * sy * sz < 0.0;
                for i in 0..segments {
                    for j in 0..segments {
                        let v00 = base + (i * (segments + 1) + j) as u32;
                        let v01 = base + (i * (segments + 1) + j + 1) as u32;
                        let v10 = base + ((i + 1) * (segments + 1) + j) as u32;
                        let v11 = base + ((i + 1) * (segments + 1) + j + 1) as u32;
                        if j == 0 {
                            if flip {
                                indices.extend_from_slice(&[v11, v01, v00]);
                            } else {
                                indices.extend_from_slice(&[v00, v01, v11]);
                            }
                        } else if flip {
                            indices.extend_from_slice(&[v11, v01, v00, v10, v11, v00]);
                        } else {
                            indices.extend_from_slice(&[v00, v01, v11, v00, v11, v10]);
                        }
                    }
                }
            }
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    add_box_uvs(&mut mesh, sanitized);
    mesh
}

pub fn brick_mesh_for_scale(
    cache: &mut BrickMaterialCache,
    meshes: &mut Assets<Mesh>,
    shape: components::BrickShape,
    scale: Vec3,
) -> Handle<Mesh> {
    let key = brick_render_mesh_key(shape, scale, ViewDistance::High, false);
    brick_render_mesh(cache, meshes, key, scale)
}

pub(crate) fn brick_render_mesh_key(
    shape: components::BrickShape,
    scale: Vec3,
    detail: ViewDistance,
    disable_bevel: bool,
) -> components::BrickMeshKey {
    use components::BrickShape;

    components::BrickMeshKey {
        shape,
        scale_key: brick_mesh_scale_key(shape, scale),
        detail: match shape {
            BrickShape::Block if disable_bevel => ViewDistance::Low,
            BrickShape::Block | BrickShape::Sphere => detail,
            _ => ViewDistance::High,
        },
    }
}

pub(crate) fn brick_render_mesh(
    cache: &mut BrickMaterialCache,
    meshes: &mut Assets<Mesh>,
    key: components::BrickMeshKey,
    scale: Vec3,
) -> Handle<Mesh> {
    use components::BrickShape;

    cache
        .brick_meshes
        .entry(key)
        .or_insert_with(|| {
            let scale = sanitize_brick_scale(scale);
            meshes.add(match key.shape {
                BrickShape::Block => block_mesh_for_scale(
                    scale,
                    match key.detail {
                        ViewDistance::Low => 0,
                        ViewDistance::Medium => 1,
                        ViewDistance::High => BLOCK_EDGE_SEGMENTS,
                    },
                ),
                BrickShape::Sphere => sphere_mesh_for_scale(
                    scale,
                    match key.detail {
                        ViewDistance::Low => 6,
                        ViewDistance::Medium => 8,
                        ViewDistance::High => 16,
                    },
                ),
                BrickShape::Wedge => wedge_mesh_for_scale(scale),
                BrickShape::CornerWedge => corner_wedge_mesh_for_scale(scale),
                BrickShape::Cylinder => cylinder_brick_mesh(),
            })
        })
        .clone()
}

pub fn brick_mesh_scale_key(shape: components::BrickShape, scale: Vec3) -> [u32; 3] {
    if shape == components::BrickShape::Cylinder {
        [0; 3]
    } else {
        brick_scale_key(scale)
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct WorkspaceBevelSettings<'w, 's> {
    local: Res<'w, components::WorkspaceDisableBevels>,
    replicated: Query<'w, 's, (), (
        With<crate::common::net::components::ReplicatedDisableBevels>,
        With<lightyear::prelude::Replicated>,
    )>,
}

impl WorkspaceBevelSettings<'_, '_> {
    pub(crate) fn disable_all(&self) -> bool {
        self.local.0 || !self.replicated.is_empty()
    }
}

pub(crate) fn update_brick_meshes_on_shape_change(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: ResMut<BrickMaterialCache>,
    settings: Option<Res<GraphicsSettings>>,
    workspace_bevels: WorkspaceBevelSettings,
    mut last_settings: Local<Option<(ViewDistance, bool)>>,
    all_bricks: Query<BrickMeshQuery, Without<crate::common::game::assets::meshes::AppliedMesh>>,
    bricks: Query<
        BrickMeshQuery,
        (
            Without<crate::common::game::assets::meshes::AppliedMesh>,
            Or<(
                Changed<components::BrickShapeComponent>,
                Changed<Transform>,
                Added<components::BrickMeshKey>,
            )>,
        ),
    >,
) {
    let detail = settings.as_ref().map_or(ViewDistance::High, |settings| settings.view_distance);
    let disable_all_bevels = workspace_bevels.disable_all();
    let mut update_mesh = |(entity, shape, transform, mesh_key): BrickMeshQueryItem| {
        let key = brick_render_mesh_key(
            shape.shape,
            transform.scale,
            detail,
            disable_all_bevels || shape.disable_bevel,
        );
        if mesh_key != Some(&key) {
            let mesh = brick_render_mesh(&mut cache, &mut meshes, key, transform.scale);
            commands.entity(entity).insert((Mesh3d(mesh), key));
        }
    };

    if *last_settings != Some((detail, disable_all_bevels)) {
        *last_settings = Some((detail, disable_all_bevels));
        all_bricks.iter().for_each(&mut update_mesh);
    } else {
        bricks.iter().for_each(&mut update_mesh);
    }
}

type BrickMeshQuery = BrickMeshQueryItem<'static>;
type BrickMeshQueryItem<'a> = (
    Entity,
    &'a components::BrickShapeComponent,
    &'a Transform,
    Option<&'a components::BrickMeshKey>,
);
