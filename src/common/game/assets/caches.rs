use std::collections::{HashMap, HashSet};

use super::components::ImageFace;
use super::meshdata::{
    LoadedMeshAsset, LoadedMeshData, build_bevy_mesh, mesh_bounds, normalize_mesh_data,
};
use crate::common::game::bricks::components::{Brick, BrickShape, BrickShapeComponent};
use avian3d::prelude::{Collider, TrimeshFlags};
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::log::{info, warn};
use bevy::pbr::StandardMaterial;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::TextureFormat;

pub(crate) const FACE_INSET: f32 = 0.04 * 0.28;

pub(crate) const FACE_OFFSET: f32 = 0.001;

pub(crate) const OVERLAY_THICKNESS: f32 = 0.001;

pub(crate) const BLOCK_MESH_HALF_EXTENTS: Vec3 = Vec3::new(2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28);

#[derive(Resource, Default)]
pub struct ImageAssetCache {
    pub images: HashMap<u32, Handle<Image>>,
    pub materials: HashMap<u32, Handle<StandardMaterial>>,
    pub plane_mesh: Option<Handle<Mesh>>,
}

#[derive(Resource, Default)]
pub struct PendingImageFetches(pub HashSet<u32>);

#[derive(Resource, Default)]
pub struct MeshAssetCache {
    pub meshes: HashMap<(u32, bool), Handle<Mesh>>,
    pub materials: HashMap<(u32, bool), Handle<StandardMaterial>>,
    pub meta: HashMap<u32, MeshAssetMeta>,
    pub colliders: HashMap<(u32, bool), Collider>,
}

#[derive(Clone, Debug)]
pub struct MeshAssetMeta {
    pub size_studs: Vec3,
    pub normalized_size_studs: Vec3,
    pub rotation: Quat,
}

#[derive(Resource, Default)]
pub struct PendingMeshFetches(pub HashSet<u32>);

#[derive(Resource, Default)]
pub struct PendingMeshTextureFetches(pub HashSet<u32>);

#[derive(Resource, Default)]
pub struct MeshTextureCache {
    pub sidecars: HashMap<u32, Option<Handle<Image>>>,
    pub materials: HashMap<(u32, bool, bool, u32), Handle<StandardMaterial>>,
}

#[derive(Resource, Default)]
pub struct AppliedTextureOverrides(pub HashMap<Entity, Handle<StandardMaterial>>);

pub(crate) fn current_user_ukey(
    auth_store: Option<Res<crate::studio::auth::StudioAuthStore>>,
    client_ukey: Option<Res<crate::client::ClientUkey>>,
) -> Option<String> {
    if let Some(ukey) = auth_store
        .as_ref()
        .and_then(|store| store.credentials.clone())
        .map(|creds| creds.ukey)
        .filter(|ukey| !ukey.is_empty())
    {
        return Some(ukey);
    }
    client_ukey
        .map(|ukey| ukey.0.clone())
        .filter(|ukey| !ukey.is_empty())
}
