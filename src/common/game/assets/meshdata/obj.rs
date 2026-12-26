use std::collections::HashMap;

use bevy::math::{DVec3, Vec3};
use obj::{IndexTuple, LoadConfig, ObjData};

use super::LoadedMeshData;

fn triangulate(points: &[DVec3]) -> Result<Vec<usize>, String> {
    if points.len() <= 3 {
        return Ok(if points.len() == 3 {
            vec![0, 1, 2]
        } else {
            Vec::new()
        });
    }

    let origin = points[0];
    let area: DVec3 = points[1..]
        .windows(2)
        .map(|pair| (pair[0] - origin).cross(pair[1] - origin))
        .sum();
    let mut axes = [0, 1, 2];
    axes.sort_by(|&a, &b| area[b].abs().total_cmp(&area[a].abs()));
    let complete = (points.len() - 2) * 3;
    let mut best = Vec::new();
    for axis in axes {
        if area[axis] == 0.0 {
            break;
        }
        let projected: Vec<_> = points
            .iter()
            .flat_map(|point| {
                let point = *point - origin;
                [point[(axis + 1) % 3], point[(axis + 2) % 3]]
            })
            .collect();
        let mut indices = earcutr::earcut(&projected, &[], 2)
            .map_err(|error| format!("failed to triangulate obj polygon: {error}"))?;
        if area[axis] < 0.0 {
            for triangle in indices.chunks_exact_mut(3) {
                triangle.swap(1, 2);
            }
        }
        if indices.len() == complete {
            return Ok(indices);
        }
        if indices.len() > best.len() {
            best = indices;
        }
    }

    let extent = points
        .iter()
        .map(|p| (*p - origin).length())
        .fold(0.0, f64::max);
    let plane = area.try_normalize();
    if plane.is_none_or(|plane| {
        points
            .iter()
            .any(|point| (*point - origin).dot(plane).abs() > extent * 1e-6)
    }) {
        return Ok((1..points.len() - 1).flat_map(|i| [0, i, i + 1]).collect());
    }
    Ok(best)
}

fn append_polygon(
    mesh: &mut LoadedMeshData,
    opposed_triangles: &mut Vec<usize>,
    corners: &[IndexTuple],
    model: &ObjData,
) -> Result<(), String> {
    let mut points = Vec::with_capacity(corners.len());
    for &IndexTuple(position, uv, normal) in corners {
        let Some(&point) = model.position.get(position) else {
            return Err("obj face position index out of bounds".into());
        };
        if uv.is_some_and(|index| index >= model.texture.len())
            || normal.is_some_and(|index| index >= model.normal.len())
        {
            return Err("obj face attribute index out of bounds".into());
        }
        points.push(Vec3::from(point).as_dvec3());
    }
    if points.iter().any(|point| !point.is_finite()) {
        return Ok(());
    }
    for triangle in triangulate(&points)?.chunks_exact(3) {
        let indices = [triangle[0], triangle[1], triangle[2]];
        let [a, b, c] = indices.map(|index| points[index]);
        let Some(normal) = (b - a).cross(c - a).try_normalize().map(DVec3::as_vec3) else {
            continue;
        };
        let corners = indices.map(|index| corners[index]);
        let normals = corners.map(|IndexTuple(_, _, normal)| {
            normal.and_then(|index| Vec3::from(model.normal[index]).try_normalize())
        });
        if normals
            .iter()
            .all(|n| n.is_some_and(|n| normal.dot(n) < -1e-4))
        {
            opposed_triangles.push(mesh.indices.len());
        }
        let include_uvs = !mesh.uvs.is_empty() || corners.iter().any(|corner| corner.1.is_some());
        if include_uvs && mesh.uvs.is_empty() {
            mesh.uvs.resize(mesh.positions.len(), [0.0; 2]);
        }
        for (IndexTuple(position, uv, _), authored_normal) in corners.into_iter().zip(normals) {
            mesh.indices.push(mesh.positions.len() as u32);
            mesh.positions.push(model.position[position]);
            mesh.normals
                .push(authored_normal.unwrap_or(normal).to_array());
            if include_uvs {
                let uv = uv
                    .map(|index| model.texture[index])
                    .filter(|uv| uv.iter().all(|value| value.is_finite()));
                mesh.uvs.push(uv.unwrap_or_default());
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Edge {
    uses: usize,
    forward: usize,
}

fn edges(positions: &[[f32; 3]]) -> impl Iterator<Item = (([u32; 3], [u32; 3]), bool)> {
    let points = [0, 1, 2].map(|i| positions[i].map(|x| if x == 0.0 { 0 } else { x.to_bits() }));
    [(0, 1), (1, 2), (2, 0)].into_iter().map(move |(i, j)| {
        let (a, b) = (points[i], points[j]);
        if a < b {
            ((a, b), true)
        } else {
            ((b, a), false)
        }
    })
}

fn repair_opposed_triangles(mesh: &mut LoadedMeshData, opposed_triangles: &[usize]) {
    if opposed_triangles.is_empty() {
        return;
    }
    let mut shared = HashMap::<_, Edge>::new();
    for &start in opposed_triangles {
        for (key, _) in edges(&mesh.positions[start..start + 3]) {
            shared.entry(key).or_default();
        }
    }
    for triangle in mesh.positions.chunks_exact(3) {
        for (key, forward) in edges(triangle) {
            if let Some(edge) = shared.get_mut(&key) {
                edge.uses += 1;
                edge.forward += usize::from(forward);
            }
        }
    }
    for &start in opposed_triangles {
        let points = &mesh.positions[start..start + 3];
        if edges(points).any(|(key, _)| {
            let edge = &shared[&key];
            edge.uses == 2 && edge.forward == 1
        }) {
            let [a, b, c] = [0, 1, 2].map(|index| Vec3::from(points[index]).as_dvec3());
            let normal = (b - a).cross(c - a).normalize().as_vec3().to_array();
            mesh.normals[start..start + 3].fill(normal);
        } else {
            mesh.indices.swap(start + 1, start + 2);
        }
    }
}

pub fn load_obj_preserve_origin(bytes: &[u8]) -> Result<LoadedMeshData, String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let model = ObjData::load_buf_with_config(bytes, LoadConfig { strict: false })
        .map_err(|error| format!("failed to parse obj: {error}"))?;
    let mut mesh = LoadedMeshData::default();
    let mut opposed_triangles = Vec::new();
    for object in &model.objects {
        for group in &object.groups {
            for polygon in &group.polys {
                append_polygon(&mut mesh, &mut opposed_triangles, &polygon.0, &model)?;
            }
        }
    }
    if mesh.positions.is_empty() {
        return Err("no geometry found in obj".to_string());
    }
    repair_opposed_triangles(&mut mesh, &opposed_triangles);
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concave_polygon_keeps_its_area_and_winding_in_both_directions() {
        let vertices = "v 0 0 0\nv 3 0 0\nv 3 3 0\nv 2 1 0\nv 0 3 0\n";
        for (face, winding) in [("f 1 2 3 4 5", 1.0), ("f 5 4 3 2 1", -1.0)] {
            let mesh = load_obj_preserve_origin(format!("{vertices}{face}\n").as_bytes()).unwrap();
            assert_eq!(mesh.indices.len(), 9);
            let mut doubled_area = 0.0;
            for triangle in mesh.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(mesh.positions[triangle[i] as usize]));
                let area = (b - a).cross(c - a).z * winding;
                assert!(area > 0.0);
                doubled_area += area;
            }
            assert_eq!(doubled_area, 12.0);
        }
    }

    #[test]
    fn folded_quad_keeps_its_boundary_when_projection_loses_a_corner() {
        let mesh =
            load_obj_preserve_origin(b"v 0 0 0\nv 1 1 1\nv 1 -1 1\nv 0 0.1 0.1\nf 1 2 3 4\n")
                .unwrap();
        assert_eq!(mesh.indices.len(), 6);
        assert!(mesh.positions.contains(&[0.0, 0.1, 0.1]));
    }

    #[test]
    fn mixed_corner_attributes_stay_with_their_vertices() {
        let mesh = load_obj_preserve_origin(
            b"v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\n\
              vt 0.25 0.75\nvn 0 0.6 0.8\n\
              f 1 2 3\nf -4 -1/-1/-1 -3\n",
        )
        .unwrap();
        assert_eq!(
            mesh.uvs,
            [
                [0.0; 2],
                [0.0; 2],
                [0.0; 2],
                [0.0; 2],
                [0.25, 0.75],
                [0.0; 2]
            ]
        );
        assert_eq!(
            mesh.normals,
            [
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.6, 0.8],
                [0.0, 1.0, 0.0],
            ]
        );
    }

    #[test]
    fn opposed_normals_do_not_reverse_consistent_winding_across_a_seam() {
        let mesh = load_obj_preserve_origin(
            b"v 0 0 0\nv 1 0 0\nv 1 1 0\nv -0 0 0\nv 1 1 0\nv 0 1 0\n\
              vn 0 0 1\nvn 0 0 -1\nf 1//1 2//1 3//1\nf 4//2 5//2 6//2\n",
        )
        .unwrap();
        assert_eq!(mesh.indices, [0, 1, 2, 3, 4, 5]);
        assert_eq!(mesh.normals, [[0.0, 0.0, 1.0]; 6]);
    }
}
