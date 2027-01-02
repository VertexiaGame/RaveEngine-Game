use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use avian3d::prelude::Collider;
use bevy::prelude::*;

pub(crate) const FACE_OFFSET: f32 = 0.001;

pub(crate) const OVERLAY_THICKNESS: f32 = 0.001;

pub(crate) const BLOCK_MESH_HALF_EXTENTS: Vec3 = Vec3::new(2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28);

#[derive(Resource, Default)]
pub struct ImageAssetCache {
    pub images: HashMap<u32, Handle<Image>>,
    pub materials: HashMap<u32, Handle<StandardMaterial>>,
    pub(crate) empty_decal: Option<Handle<StandardMaterial>>,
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
    pub dynamic_colliders: HashMap<(u32, bool), Collider>,
    scaled_colliders: Mutex<HashMap<(u32, bool, bool), Collider>>,
}

impl MeshAssetCache {
    pub(crate) fn scaled_collider(
        &self,
        key: (u32, bool),
        dynamic: bool,
        scale: Vec3,
    ) -> Option<Collider> {
        let source = if dynamic {
            self.dynamic_colliders.get(&key)?
        } else {
            self.colliders.get(&key)?
        };
        if source.scale() == scale {
            return Some(source.clone());
        }

        let mut scaled = self.scaled_colliders.lock().unwrap();
        let slot = (key.0, key.1, dynamic);
        if let Some(cached) = scaled.get(&slot)
            && cached.scale() == scale
            && Arc::ptr_eq(&cached.shape().0, &source.shape().0)
        {
            return Some(cached.clone());
        }
        let mut collider = source.clone();
        collider.set_scale(scale, 32);
        scaled.insert(slot, collider.clone());
        Some(collider)
    }

    pub(crate) fn retain_scaled_colliders(&mut self, active: &HashSet<u32>) {
        self.scaled_colliders
            .get_mut()
            .unwrap()
            .retain(|(id, _, _), _| active.contains(id));
    }

    pub(crate) fn for_playtest_server(&self) -> Self {
        Self {
            meta: self.meta.clone(),
            colliders: self.colliders.clone(),
            dynamic_colliders: self.dynamic_colliders.clone(),
            ..default()
        }
    }
}

#[derive(Clone, Debug)]
pub struct MeshAssetMeta {
    pub size_studs: Vec3,
    pub normalized_size_studs: Vec3,
    pub rotation: Quat,
}

#[derive(Resource, Default)]
pub struct PendingMeshFetches(pub HashSet<u32>);

#[derive(Resource)]
pub(crate) struct RenderMeshAssets;

#[derive(Resource, Default)]
pub struct PendingMeshTextureFetches(pub HashSet<u32>);

#[derive(Resource, Default)]
pub struct MeshTextureCache {
    pub sidecars: HashMap<u32, Option<Handle<Image>>>,
}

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
