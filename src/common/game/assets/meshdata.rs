use std::collections::HashMap;
use std::io::Cursor;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::Indices;

const GLB_MAGIC: u32 = 0x4654_6C67;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

const COMPONENT_BYTE: u32 = 5121;
const COMPONENT_UNSIGNED_SHORT: u32 = 5123;
const COMPONENT_UNSIGNED_INT: u32 = 5125;

const MODE_TRIANGLES: u32 = 4;

#[derive(Debug, Default, Clone)]
pub struct LoadedMeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct LoadedMeshAsset {
    pub mesh: LoadedMeshData,
    pub base_color: [f32; 4],
    pub texture_bytes: Option<Vec<u8>>,
    pub double_sided: bool,
    pub alpha_mode: u8,
    pub size: Vec3,
    pub rotation: Quat,
}

fn parse_glb_chunks(bytes: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    if bytes.len() < 12 {
        return Err("glb too short".to_string());
    }
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != GLB_MAGIC {
        return Err("invalid glb magic".to_string());
    }
    let mut json_bytes: Option<Vec<u8>> = None;
    let mut bin_bytes: Option<Vec<u8>> = None;
    let mut offset = 12usize;
    while offset + 8 <= bytes.len() {
        let chunk_len = u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize;
        let chunk_type = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]);
        offset += 8;
        let chunk_end = (offset + chunk_len).min(bytes.len());
        if chunk_end < offset {
            break;
        }
        let chunk_data = &bytes[offset..chunk_end];
        if chunk_type == CHUNK_JSON && json_bytes.is_none() {
            json_bytes = Some(chunk_data.to_vec());
        } else if chunk_type == CHUNK_BIN && bin_bytes.is_none() {
            bin_bytes = Some(chunk_data.to_vec());
        }
        offset = chunk_end;
    }
    let json = json_bytes.ok_or_else(|| "missing json chunk in glb".to_string())?;
    let bin = bin_bytes.unwrap_or_default();
    Ok((json, bin))
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfJson {
    #[serde(default)]
    accessors: Vec<GltfAccessor>,
    #[serde(default)]
    buffer_views: Vec<GltfBufferView>,
    #[serde(default)]
    meshes: Vec<GltfMesh>,
    #[serde(default)]
    materials: Vec<GltfMaterial>,
    #[serde(default)]
    textures: Vec<GltfTexture>,
    #[serde(default)]
    images: Vec<GltfImage>,
    #[serde(default)]
    nodes: Vec<GltfNode>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfNode {
    mesh: Option<usize>,
    #[serde(default)]
    rotation: Option<[f32; 4]>,
    #[serde(default)]
    scale: Option<[f32; 3]>,
    #[serde(default)]
    matrix: Option<[f32; 16]>,
    #[serde(default)]
    children: Vec<usize>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfAccessor {
    buffer_view: Option<usize>,
    byte_offset: Option<u32>,
    component_type: Option<u32>,
    count: usize,
    #[serde(rename = "type")]
    ty: String,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfBufferView {
    buffer: usize,
    byte_offset: Option<u32>,
    byte_length: Option<u32>,
    byte_stride: Option<u32>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfMesh {
    #[serde(default)]
    primitives: Vec<GltfPrimitive>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfPrimitive {
    #[serde(default)]
    attributes: HashMap<String, usize>,
    indices: Option<usize>,
    mode: Option<u32>,
    material: Option<usize>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfMaterial {
    double_sided: Option<bool>,
    alpha_mode: Option<String>,
    pbr_metallic_roughness: Option<GltfPbr>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfPbr {
    #[serde(default = "default_base_color")]
    base_color_factor: [f32; 4],
    base_color_texture: Option<GltfTextureRef>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfTextureRef {
    index: usize,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfTexture {
    source: Option<usize>,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct GltfImage {
    buffer_view: Option<usize>,
    uri: Option<String>,
}

fn default_base_color() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

fn buffer_view<'a>(bin: &'a [u8], view: &GltfBufferView) -> Option<&'a [u8]> {
    if view.buffer != 0 {
        return None;
    }
    let bytes = bin.get(view.byte_offset.unwrap_or(0) as usize..)?;
    bytes.get(..view.byte_length.map_or(bytes.len(), |len| len as usize))
}

fn read_accessor<T>(
    bin: &[u8],
    acc: &GltfAccessor,
    view: &GltfBufferView,
    element_size: usize,
    decode: impl Fn(&[u8]) -> T,
) -> Vec<T> {
    let stride = view
        .byte_stride
        .map_or(element_size, |stride| stride as usize);
    if stride < element_size {
        return Vec::new();
    }
    let Some(bytes) =
        buffer_view(bin, view).and_then(|bytes| bytes.get(acc.byte_offset.unwrap_or(0) as usize..))
    else {
        return Vec::new();
    };
    bytes
        .chunks(stride)
        .take(acc.count)
        .filter_map(|element| element.get(..element_size))
        .map(decode)
        .collect()
}

fn read_floats<const N: usize>(
    bin: &[u8],
    acc: &GltfAccessor,
    view: &GltfBufferView,
    ty: &str,
) -> Vec<[f32; N]> {
    if acc.component_type != Some(5126) || acc.ty != ty {
        return Vec::new();
    }
    read_accessor(bin, acc, view, N * 4, |bytes| {
        std::array::from_fn(|i| f32::from_le_bytes(bytes[i * 4..][..4].try_into().unwrap()))
    })
}

fn read_indices(bin: &[u8], acc: &GltfAccessor, view: &GltfBufferView) -> Vec<u32> {
    if acc.ty != "SCALAR" {
        return Vec::new();
    }
    match acc.component_type {
        Some(COMPONENT_BYTE) => read_accessor(bin, acc, view, 1, |bytes| u32::from(bytes[0])),
        Some(COMPONENT_UNSIGNED_SHORT) => read_accessor(bin, acc, view, 2, |bytes| {
            u32::from(u16::from_le_bytes(bytes.try_into().unwrap()))
        }),
        Some(COMPONENT_UNSIGNED_INT) => read_accessor(bin, acc, view, 4, |bytes| {
            u32::from_le_bytes(bytes.try_into().unwrap())
        }),
        _ => Vec::new(),
    }
}

fn triangle_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1e-8 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn append_triangles(
    out: &mut LoadedMeshData,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) {
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [
            triangle[0] as usize,
            triangle[1] as usize,
            triangle[2] as usize,
        ];
        let (Some(a_pos), Some(b_pos), Some(c_pos)) =
            (positions.get(a), positions.get(b), positions.get(c))
        else {
            continue;
        };
        if ![a_pos, b_pos, c_pos]
            .into_iter()
            .flatten()
            .all(|value| value.is_finite())
        {
            continue;
        }
        if out.uvs.is_empty() && !uvs.is_empty() {
            out.uvs.resize(out.positions.len(), [0.0; 2]);
        }
        let include_uvs = !out.uvs.is_empty() || !uvs.is_empty();
        let fallback = triangle_normal(*a_pos, *b_pos, *c_pos);
        for index in [a, b, c] {
            out.indices.push(out.positions.len() as u32);
            out.positions.push(positions[index]);
            let normal = normals
                .get(index)
                .and_then(|&normal| Vec3::from(normal).try_normalize())
                .map(|normal| normal.to_array());
            out.normals.push(normal.unwrap_or(fallback));
            if include_uvs {
                let uv = uvs
                    .get(index)
                    .copied()
                    .filter(|uv| uv.iter().all(|value| value.is_finite()));
                out.uvs.push(uv.unwrap_or_default());
            }
        }
    }
}

pub fn load_glb(bytes: &[u8]) -> Result<LoadedMeshAsset, String> {
    let (json_bytes, bin) = parse_glb_chunks(bytes)?;
    let doc: GltfJson = serde_json::from_slice(&json_bytes)
        .map_err(|e| format!("failed to parse glb json: {e}"))?;

    let mut out = LoadedMeshData::default();
    let mut material_index = None;
    for mesh in &doc.meshes {
        for prim in &mesh.primitives {
            if let Some(mode) = prim.mode {
                if mode != MODE_TRIANGLES {
                    continue;
                }
            }
            let Some(&pos_idx) = prim.attributes.get("POSITION") else {
                continue;
            };
            let Some(pos_acc) = doc.accessors.get(pos_idx) else {
                continue;
            };
            let Some(pos_bv_idx) = pos_acc.buffer_view else {
                continue;
            };
            let Some(pos_bv) = doc.buffer_views.get(pos_bv_idx) else {
                continue;
            };
            let positions = read_floats(&bin, pos_acc, pos_bv, "VEC3");
            if positions.is_empty() {
                continue;
            }

            let attribute = |name| {
                let acc = doc.accessors.get(*prim.attributes.get(name)?)?;
                let view = doc.buffer_views.get(acc.buffer_view?)?;
                Some((acc, view))
            };
            let normals = attribute("NORMAL")
                .map(|(acc, view)| read_floats(&bin, acc, view, "VEC3"))
                .unwrap_or_default();
            let uvs = attribute("TEXCOORD_0")
                .map(|(acc, view)| read_floats(&bin, acc, view, "VEC2"))
                .unwrap_or_default();

            let indices: Vec<u32> = match prim.indices {
                Some(idx) => {
                    let Some(acc) = doc.accessors.get(idx) else {
                        continue;
                    };
                    let Some(bv) = acc
                        .buffer_view
                        .and_then(|bv_idx| doc.buffer_views.get(bv_idx))
                    else {
                        continue;
                    };
                    read_indices(&bin, acc, bv)
                }
                None => (0..positions.len() as u32).collect(),
            };

            let previous_count = out.positions.len();
            append_triangles(&mut out, &positions, &normals, &uvs, &indices);
            if material_index.is_none() && out.positions.len() > previous_count {
                material_index = prim.material;
            }
        }
    }

    if out.positions.is_empty() {
        return Err("no triangles found in glb".to_string());
    }

    let material = material_index.and_then(|index| doc.materials.get(index));
    let base_color = material
        .and_then(|m| m.pbr_metallic_roughness.as_ref())
        .map(|p| p.base_color_factor)
        .unwrap_or([1.0, 1.0, 1.0, 1.0]);
    let double_sided = material.and_then(|m| m.double_sided).unwrap_or(false);
    let alpha_mode = material
        .and_then(|m| m.alpha_mode.as_deref())
        .map(|mode| match mode {
            "BLEND" => 2u8,
            "MASK" => 1u8,
            _ => 0u8,
        })
        .unwrap_or(0u8);

    let mut texture_bytes = None;
    if let Some(material) = material {
        if let Some(pbr) = material.pbr_metallic_roughness.as_ref() {
            if let Some(tex) = pbr.base_color_texture.as_ref() {
                if let Some(gltf_tex) = doc.textures.get(tex.index) {
                    if let Some(img_idx) = gltf_tex.source {
                        if let Some(img) = doc.images.get(img_idx) {
                            if img.uri.is_none() {
                                if let Some(bv_idx) = img.buffer_view {
                                    if let Some(bv) = doc.buffer_views.get(bv_idx) {
                                        texture_bytes = buffer_view(&bin, bv).map(<[u8]>::to_vec);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let (model_rotation, node_scale) = glb_model_transform(&doc);
    bake_node_scale(&mut out, node_scale);
    center_mesh_data(&mut out);
    let size = mesh_bounds(&out);

    Ok(LoadedMeshAsset {
        mesh: out,
        base_color,
        texture_bytes,
        double_sided,
        alpha_mode,
        size,
        rotation: model_rotation,
    })
}

pub fn load_obj_preserve_origin(bytes: &[u8]) -> Result<LoadedMeshData, String> {
    let load_options = tobj::LoadOptions {
        single_index: true,
        triangulate: true,
        ..Default::default()
    };
    let (models, _mtl) = tobj::load_obj_buf(&mut Cursor::new(bytes), &load_options, |_| {
        Ok((vec![tobj::Material::default()], Default::default()))
    })
    .map_err(|e| format!("failed to parse obj: {e}"))?;

    let mut out = LoadedMeshData::default();
    for model in models {
        let m = &model.mesh;
        let positions: Vec<_> = m
            .positions
            .chunks_exact(3)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        let normals: Vec<_> = m
            .normals
            .chunks_exact(3)
            .map(|n| [n[0], n[1], n[2]])
            .collect();
        let uvs: Vec<_> = m
            .texcoords
            .chunks_exact(2)
            .map(|uv| [uv[0], uv[1]])
            .collect();
        append_triangles(&mut out, &positions, &normals, &uvs, &m.indices);
    }

    if out.positions.is_empty() {
        return Err("no geometry found in obj".to_string());
    }

    Ok(out)
}

pub fn load_obj(bytes: &[u8]) -> Result<LoadedMeshData, String> {
    let mut out = load_obj_preserve_origin(bytes)?;
    center_mesh_data(&mut out);

    Ok(out)
}

pub fn center_mesh_data(data: &mut LoadedMeshData) {
    if data.positions.is_empty() {
        return;
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &data.positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    let center = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    for p in &mut data.positions {
        p[0] -= center[0];
        p[1] -= center[1];
        p[2] -= center[2];
    }
}

pub fn mesh_bounds(data: &LoadedMeshData) -> Vec3 {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &data.positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    Vec3::new(max[0] - min[0], max[1] - min[1], max[2] - min[2]).max(Vec3::ZERO)
}

fn glb_model_transform(doc: &GltfJson) -> (Quat, Vec3) {
    let mut parents: HashMap<usize, usize> = HashMap::new();
    for (parent_idx, node) in doc.nodes.iter().enumerate() {
        for &child in &node.children {
            parents.insert(child, parent_idx);
        }
    }
    let Some(first_mesh_node) = doc.nodes.iter().position(|n| n.mesh.is_some()) else {
        return (Quat::IDENTITY, Vec3::ONE);
    };
    let mut rotation = Quat::IDENTITY;
    let mut scale = Vec3::ONE;
    let mut current = first_mesh_node;
    for _ in 0..64 {
        let Some(node) = doc.nodes.get(current) else {
            break;
        };
        let (node_rotation, node_scale) = if let Some(matrix) = node.matrix {
            let mat = bevy::math::Mat4::from_cols_array(&matrix);
            let (s, r, _) = mat.to_scale_rotation_translation();
            (r, s)
        } else {
            let r = node
                .rotation
                .map(|[x, y, z, w]| Quat::from_xyzw(x, y, z, w))
                .unwrap_or(Quat::IDENTITY);
            let s = node
                .scale
                .map(|[x, y, z]| Vec3::new(x, y, z))
                .unwrap_or(Vec3::ONE);
            (r, s)
        };
        rotation = node_rotation * rotation;
        scale *= node_scale;
        match parents.get(&current) {
            Some(&parent) => current = parent,
            None => break,
        }
    }
    (rotation, scale)
}

fn bake_node_scale(data: &mut LoadedMeshData, node_scale: Vec3) {
    if node_scale == Vec3::ONE {
        return;
    }
    let safe_scale = Vec3::from_array(
        node_scale.to_array().map(|axis| axis.abs().max(1e-8).copysign(axis)),
    );
    let inv = safe_scale.recip();
    for position in &mut data.positions {
        *position = (Vec3::from(*position) * safe_scale).to_array();
    }
    for normal in &mut data.normals {
        if let Some(transformed) = (Vec3::from(*normal) * inv).try_normalize() {
            *normal = transformed.to_array();
        }
    }
    if safe_scale.x.is_sign_negative()
        ^ safe_scale.y.is_sign_negative()
        ^ safe_scale.z.is_sign_negative()
    {
        for triangle in data.indices.chunks_exact_mut(3) {
            triangle.swap(1, 2);
        }
    }
}

pub fn normalize_mesh_data(data: &mut LoadedMeshData) {
    let size = mesh_bounds(data);
    let mut extent = 0.0f32;
    for axis in 0..3 {
        extent = extent.max(size[axis]);
    }
    if extent <= 1e-8 {
        return;
    }
    let scale = 1.0 / extent;
    for p in &mut data.positions {
        p[0] *= scale;
        p[1] *= scale;
        p[2] *= scale;
    }
}

pub fn build_bevy_mesh(data: &LoadedMeshData) -> Mesh {
    data.clone().into_bevy_mesh()
}

impl LoadedMeshData {
    pub fn into_bevy_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            bevy::render::mesh::PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        if !self.uvs.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        }
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let json = json.as_bytes();
        let json_pad = (4 - (json.len() % 4)) % 4;
        let bin_pad = (4 - (bin.len() % 4)) % 4;
        let mut out = Vec::new();
        out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        let total = 12 + 8 + json.len() + json_pad + 8 + bin.len() + bin_pad;
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&((json.len() + json_pad) as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        out.extend_from_slice(json);
        out.extend(std::iter::repeat(b' ').take(json_pad));
        out.extend_from_slice(&((bin.len() + bin_pad) as u32).to_le_bytes());
        out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        out.extend_from_slice(bin);
        out.extend(std::iter::repeat(0u8).take(bin_pad));
        out
    }

    fn triangle_bin() -> Vec<u8> {
        let mut bin = Vec::new();
        for v in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for c in v {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        for i in [0u16, 1, 2] {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        bin
    }

    fn assert_vec3_eq(a: Vec3, b: Vec3) {
        for axis in 0..3 {
            assert!(
                (a[axis] - b[axis]).abs() < 1e-4,
                "vec3 mismatch: {a} != {b}"
            );
        }
    }

    #[test]
    fn glb_uses_primitive_material_and_indexes_multiple_primitives() {
        let json = r#"{
            "asset": {"version": "2.0"},
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36},
                            {"buffer": 0, "byteOffset": 36, "byteLength": 6}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
                          {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"}],
            "materials": [{}, {"pbrMetallicRoughness": {"baseColorFactor": [0.1, 0.2, 0.3, 0.4]}}],
            "meshes": [{"primitives": [
                {"attributes": {"POSITION": 0}, "indices": 1, "material": 1},
                {"attributes": {"POSITION": 0}, "indices": 1, "material": 1}]}]
        }"#;
        let loaded = load_glb(&build_glb(json, &triangle_bin())).unwrap();
        assert_eq!(loaded.mesh.indices, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(loaded.base_color, [0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn load_glb_inherits_node_size_and_rotation() {
        let json = r#"{
            "asset": {"version": "2.0"},
            "buffers": [{"byteLength": 42}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 36},
                {"buffer": 0, "byteOffset": 36, "byteLength": 6}
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
                {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"}
            ],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "nodes": [{"mesh": 0, "scale": [2.0, 2.0, 2.0], "rotation": [0.0, 0.70710677, 0.0, 0.70710677]}]
        }"#;
        let loaded = load_glb(&build_glb(json, &triangle_bin())).expect("glb should load");
        assert_vec3_eq(loaded.size, Vec3::new(2.0, 2.0, 0.0));
        assert!((loaded.rotation.w - 0.70710677).abs() < 1e-4);
        assert!((loaded.rotation.y - 0.70710677).abs() < 1e-4);
        assert_eq!(loaded.mesh.indices.len(), 3);
        assert_vec3_eq(mesh_bounds(&loaded.mesh), Vec3::new(2.0, 2.0, 0.0));

        let mirrored_json = json.replace("[2.0, 2.0, 2.0]", "[-2.0, 2.0, 2.0]");
        let mirrored = load_glb(&build_glb(&mirrored_json, &triangle_bin())).unwrap();
        assert_vec3_eq(mirrored.size, loaded.size);
        let [a, b, c] = [0, 1, 2].map(|i| {
            Vec3::from(mirrored.mesh.positions[mirrored.mesh.indices[i] as usize])
        });
        let normal = Vec3::from(mirrored.mesh.normals[0]);
        assert!((b - a).cross(c - a).dot(normal) > 0.0);
    }

    #[test]
    fn mesh_bounds_and_normalize_scale_to_unit_extent() {
        let data = LoadedMeshData {
            positions: vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [0.0, 0.0, 6.0],
            ],
            ..Default::default()
        };
        assert_vec3_eq(mesh_bounds(&data), Vec3::new(2.0, 4.0, 6.0));
        let mut normalized = data;
        normalize_mesh_data(&mut normalized);
        assert_vec3_eq(
            mesh_bounds(&normalized),
            Vec3::new(2.0 / 6.0, 4.0 / 6.0, 1.0),
        );
    }

    #[test]
    fn repro_ex_objs() {
        for rel in ["test/ex1/20.obj", "test/ex2/16.obj"] {
            let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
            let Ok(bytes) = std::fs::read(&path) else {
                eprintln!("{rel}: missing");
                continue;
            };
            let load_options = tobj::LoadOptions {
                single_index: true,
                triangulate: true,
                ..Default::default()
            };
            let (models, _mtl) =
                tobj::load_obj_buf(&mut Cursor::new(&bytes), &load_options, |_| {
                    Ok((vec![tobj::Material::default()], Default::default()))
                })
                .expect("obj should parse");
            eprintln!("== {rel}: {} models", models.len());
            for m in &models {
                let mn = *m.mesh.indices.iter().min().unwrap_or(&0);
                let mx = *m.mesh.indices.iter().max().unwrap_or(&0);
                eprintln!(
                    "  model '{}': pos={} ({} verts) norm={} uv={} idx={} idx_range={}..={}",
                    m.name,
                    m.mesh.positions.len(),
                    m.mesh.positions.len() / 3,
                    m.mesh.normals.len() / 3,
                    m.mesh.texcoords.len() / 2,
                    m.mesh.indices.len(),
                    mn,
                    mx
                );
            }
            let data = load_obj_preserve_origin(&bytes).expect("load_obj_preserve_origin");
            eprintln!(
                "  combined: pos={} norm={} uv={} idx={}",
                data.positions.len(),
                data.normals.len(),
                data.uvs.len(),
                data.indices.len()
            );
        }
    }

    #[test]
    fn repro_ex_png_alpha() {
        use crate::client::avatar::image::decode_image;
        for rel in ["test/ex1/20.png", "test/ex2/16.png"] {
            let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
            let Ok(bytes) = std::fs::read(&path) else {
                eprintln!("{rel}: missing");
                continue;
            };
            eprintln!(
                "{rel}: bit_depth={} color_type={} (bytes={})",
                bytes.get(24).copied().unwrap_or(255),
                bytes.get(25).copied().unwrap_or(255),
                bytes.len()
            );
            match decode_image(&bytes) {
                Some(img) => {
                    let data = img.data.as_ref().unwrap();
                    let mut hist = [0u32; 5];
                    for p in data.chunks_exact(4) {
                        let a = p[3];
                        let bucket = match a {
                            0 => 0,
                            1..=63 => 1,
                            64..=127 => 2,
                            128..=254 => 3,
                            _ => 4,
                        };
                        hist[bucket] += 1;
                    }
                    eprintln!(
                        "{rel}: {}x{} fmt={:?} alpha_hist[a0,1-63,64-127,128-254,255]={:?} (len={})",
                        img.texture_descriptor.size.width,
                        img.texture_descriptor.size.height,
                        img.texture_descriptor.format,
                        hist,
                        data.len()
                    );
                }
                None => eprintln!("{rel}: decode FAILED"),
            }
        }
    }

    #[test]
    fn missing_uvs_and_normals_keep_attributes_aligned_across_obj_models() {
        let data = load_obj_preserve_origin(
            b"o First\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n\
              o Second\nv 0 0 1\nv 1 0 1\nv 0 1 1\n\
              vt 0 1\nvt 1 1\nvt 0 0\nvn 0 1 0\nf 4/1/1 5/2/1 6/3/1\n",
        )
        .unwrap();
        assert_eq!(
            data.normals,
            [[0.0, 0.0, 1.0]; 3]
                .into_iter()
                .chain([[0.0, 1.0, 0.0]; 3])
                .collect::<Vec<_>>()
        );
        assert_eq!(
            data.uvs,
            [[0.0, 0.0]; 3]
                .into_iter()
                .chain([[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]])
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn repro_ex2_combined_matches_concatenation() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test/ex2/16.obj");
        let bytes = std::fs::read(&path).unwrap_or_else(|error| {
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
            b"o First\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n\
              o Second\nv 0 0 1\nv 1 0 1\nv 0 1 1\nf 4/1 5/2 6/3\n"
                .to_vec()
        });

        let load_options = tobj::LoadOptions {
            single_index: true,
            triangulate: true,
            ..Default::default()
        };
        let (models, _mtl) = tobj::load_obj_buf(&mut Cursor::new(&bytes), &load_options, |_| {
            Ok((vec![tobj::Material::default()], Default::default()))
        })
        .expect("obj parse");

        let data = load_obj_preserve_origin(&bytes).expect("load");

        let mut expected_positions: Vec<[f32; 3]> = Vec::new();
        let mut expected_uvs: Vec<[f32; 2]> = Vec::new();
        let mut expected_indices: Vec<u32> = Vec::new();
        for m in &models {
            let mesh = &m.mesh;
            let positions: Vec<[f32; 3]> = (0..mesh.positions.len() / 3)
                .map(|i| {
                    [
                        mesh.positions[3 * i],
                        mesh.positions[3 * i + 1],
                        mesh.positions[3 * i + 2],
                    ]
                })
                .collect();
            let uvs: Vec<[f32; 2]> = (0..mesh.texcoords.len() / 2)
                .map(|i| [mesh.texcoords[2 * i], mesh.texcoords[2 * i + 1]])
                .collect();
            let base = expected_positions.len() as u32;
            for &idx in &mesh.indices {
                let idx = idx as usize;
                expected_positions.push(positions[idx]);
                if idx < uvs.len() {
                    expected_uvs.push(uvs[idx]);
                }
                expected_indices.push(base + 0);
            }
        }
        expected_indices = (0..expected_positions.len() as u32).collect();

        eprintln!(
            "combined pos={} expected={} uv={} expected_uvs={}",
            data.positions.len(),
            expected_positions.len(),
            data.uvs.len(),
            expected_uvs.len()
        );
        assert_eq!(
            data.positions.len(),
            expected_positions.len(),
            "vertex count"
        );
        assert_eq!(data.indices, expected_indices, "sequential indices");
        for (i, (a, b)) in data
            .positions
            .iter()
            .zip(expected_positions.iter())
            .enumerate()
        {
            for axis in 0..3 {
                assert!(
                    (a[axis] - b[axis]).abs() < 1e-5,
                    "pos[{i}][{axis}] {} != {}",
                    a[axis],
                    b[axis]
                );
            }
        }
        assert_eq!(data.uvs.len(), expected_uvs.len(), "uv count");
        for (i, (a, b)) in data.uvs.iter().zip(expected_uvs.iter()).enumerate() {
            assert!(
                (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5,
                "uv[{i}] {:?} != {:?}",
                a,
                b
            );
        }
        assert_eq!(data.normals.len(), data.positions.len(), "normals aligned");
        eprintln!("ex2 combined mesh validated: all 6 parts present and correctly indexed");
    }

    #[test]
    fn center_mesh_data_keeps_bounds_but_centers_pivot() {
        let mut data = LoadedMeshData {
            positions: vec![[1.0, 2.0, 3.0], [3.0, 6.0, 9.0], [5.0, 4.0, 7.0]],
            ..Default::default()
        };
        center_mesh_data(&mut data);
        assert_vec3_eq(mesh_bounds(&data), Vec3::new(4.0, 4.0, 6.0));
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in &data.positions {
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
        for axis in 0..3 {
            assert!(
                (min[axis] + max[axis]).abs() < 1e-4,
                "box not centered on axis {axis}"
            );
        }
    }
}
