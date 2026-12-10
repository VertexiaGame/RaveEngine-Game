use crate::common::game::assets::SurfaceTexture;
use super::components;
use super::studs;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{ExtendedMaterial, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};

#[derive(Resource, Default)]
pub struct BrickMaterialCache {
    pub studs_materials: std::collections::HashMap<
        (components::BrickMaterial, u8, [u8; 4]),
        Handle<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>,
    >,
    pub plain_materials: std::collections::HashMap<
        (components::BrickMaterial, [u8; 4]),
        Handle<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
    >,
    pub block_meshes: std::collections::HashMap<[u32; 3], Handle<Mesh>>,
    pub sphere_mesh: Option<Handle<Mesh>>,
    pub cylinder_mesh: Option<Handle<Mesh>>,
    pub wedge_mesh: Option<Handle<Mesh>>,
    pub corner_wedge_mesh: Option<Handle<Mesh>>,
}

pub struct SurfaceMaps {
    pub folder: &'static str,
    pub extension: &'static str,
    pub color: Option<Handle<Image>>,
    pub normal: Option<Handle<Image>>,
    pub roughness: Option<Handle<Image>>,
    pub metallic: Option<Handle<Image>>,
    pub occlusion: Option<Handle<Image>>,
    pub merged: Handle<Image>,
    pub merged_ready: bool,
}

#[derive(Resource, Default)]
pub struct SurfaceLibrary {
    pub surfaces: std::collections::HashMap<components::BrickMaterial, SurfaceMaps>,
}

#[derive(Resource)]
pub struct WorkspaceShowStuds {
    pub enabled: bool,
}

pub const BRICK_PERCEPTUAL_ROUGHNESS: f32 = 0.5;

pub const BRICK_METALLIC: f32 = 0.0;

pub const BRICK_REFLECTANCE: f32 = 0.5;

pub const MAPPED_PERCEPTUAL_ROUGHNESS: f32 = 1.0;

pub const MAPPED_METALLIC: f32 = 1.0;

pub const MAPPED_REFLECTANCE: f32 = 0.5;

pub const STUD_FADE_END_DISTANCE: f32 = 16.0;

pub const SURFACE_UV_SCALE: f32 = 0.5;

pub fn surface_uv_scale(_surface: components::BrickMaterial) -> Vec2 {
    Vec2::splat(SURFACE_UV_SCALE)
}

impl Default for WorkspaceShowStuds {
    fn default() -> Self {
        Self { enabled: true }
    }
}

pub fn quantize_color(base_color: Color) -> Color {
    let srgba = base_color.to_srgba();
    let quantize = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() / 255.0;
    Color::srgba(
        quantize(srgba.red),
        quantize(srgba.green),
        quantize(srgba.blue),
        quantize(srgba.alpha),
    )
}

pub(crate) fn color_cache_key(base_color: Color) -> [u8; 4] {
    let srgba = quantize_color(base_color).to_srgba();
    [
        (srgba.red * 255.0).round() as u8,
        (srgba.green * 255.0).round() as u8,
        (srgba.blue * 255.0).round() as u8,
        (srgba.alpha * 255.0).round() as u8,
    ]
}

pub(crate) fn surface_base_material(
    surface: components::BrickMaterial,
    library: Option<&SurfaceLibrary>,
    base_color: Color,
) -> StandardMaterial {
    let quantized = quantize_color(base_color);
    let alpha_mode = if quantized.alpha() < 1.0 {
        AlphaMode::Blend
    } else {
        AlphaMode::Opaque
    };
    match surface {
        components::BrickMaterial::SmoothPlastic => StandardMaterial {
            base_color: quantized,
            perceptual_roughness: BRICK_PERCEPTUAL_ROUGHNESS,
            metallic: BRICK_METALLIC,
            reflectance: BRICK_REFLECTANCE,
            alpha_mode,
            ..default()
        },
        mapped => {
            let maps = library.and_then(|library| library.surfaces.get(&mapped));
            let (base_color_texture, normal_map_texture, metallic_roughness_texture, occlusion_texture) =
                match maps {
                    Some(maps) => (
                        maps.color.clone(),
                        maps.normal.clone(),
                        Some(maps.merged.clone()),
                        Some(maps.merged.clone()),
                    ),
                    None => (None, None, None, None),
                };
            StandardMaterial {
                base_color: quantized,
                base_color_texture,
                perceptual_roughness: MAPPED_PERCEPTUAL_ROUGHNESS,
                metallic: MAPPED_METALLIC,
                reflectance: MAPPED_REFLECTANCE,
                alpha_mode,
                normal_map_texture,
                metallic_roughness_texture,
                occlusion_texture,
                uv_transform: bevy::math::Affine2::from_scale(surface_uv_scale(mapped)),
                ..default()
            }
        }
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|value| {
        let value = value.trim().to_lowercase();
        matches!(value.as_str(), "1" | "true" | "yes" | "on")
    })
}

pub fn studs_shader_disabled_by_env() -> bool {
    static DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DISABLED.get_or_init(|| env_flag("VERTIGO_NO_STUDS"))
}

pub fn simple_studs_by_env() -> bool {
    static SIMPLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SIMPLE.get_or_init(|| env_flag("VERTIGO_SIMPLE_STUDS"))
}

pub fn studs_style_for_shape(shape: components::BrickShape) -> u8 {
    if simple_studs_by_env() {
        return 0;
    }
    match shape {
        components::BrickShape::Sphere => 1,
        components::BrickShape::Cylinder => 2,
        _ => 0,
    }
}

pub fn studs_material_for_color(
    cache: &mut BrickMaterialCache,
    studs_materials: &mut Assets<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>,
    studs_assets: &studs::StudsAssets,
    library: Option<&SurfaceLibrary>,
    surface: components::BrickMaterial,
    base_color: Color,
    style: u8,
) -> Handle<ExtendedMaterial<StandardMaterial, studs::StudsExtension>> {
    let cache_key = (surface, style, color_cache_key(base_color));

    if let Some(existing) = cache.studs_materials.get(&cache_key) {
        existing.clone()
    } else {
        let new_mat = studs_materials.add(ExtendedMaterial {
            base: surface_base_material(surface, library, base_color),
            extension: studs::StudsExtension::from_assets(studs_assets, style),
        });
        cache.studs_materials.insert(cache_key, new_mat.clone());
        new_mat
    }
}

pub fn plain_material_for_color(
    cache: &mut BrickMaterialCache,
    plain_materials: &mut Assets<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
    library: Option<&SurfaceLibrary>,
    surface: components::BrickMaterial,
    base_color: Color,
) -> Handle<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>> {
    let cache_key = (surface, color_cache_key(base_color));

    if let Some(existing) = cache.plain_materials.get(&cache_key) {
        existing.clone()
    } else {
        let new_mat = plain_materials.add(ExtendedMaterial {
            base: surface_base_material(surface, library, base_color),
            extension: studs::ShadowOpacityExtension::default(),
        });
        cache.plain_materials.insert(cache_key, new_mat.clone());
        new_mat
    }
}

pub fn swap_brick_material(
    commands: &mut Commands,
    entity: Entity,
    want_studs: bool,
    cache: &mut BrickMaterialCache,
    studs_materials: &mut Assets<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>,
    plain_materials: &mut Assets<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
    studs_assets: &studs::StudsAssets,
    library: Option<&SurfaceLibrary>,
    surface: components::BrickMaterial,
    shape: components::BrickShape,
    base_color: Color,
) {
    let mut cmd = commands.entity(entity);
    if want_studs {
        cmd.try_remove::<MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>>();
        cmd.try_insert(MeshMaterial3d(studs_material_for_color(
            cache,
            studs_materials,
            studs_assets,
            library,
            surface,
            base_color,
            studs_style_for_shape(shape),
        )));
    } else {
        cmd.try_remove::<MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>();
        cmd.try_insert(MeshMaterial3d(plain_material_for_color(
            cache,
            plain_materials,
            library,
            surface,
            base_color,
        )));
    }
}

fn repeating_sampler() -> bevy::image::ImageSampler {
    bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        mipmap_filter: bevy::image::ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    })
}

fn load_surface(
    asset_server: &AssetServer,
    images: &mut Assets<Image>,
    folder: &'static str,
    prefix: &'static str,
    extension: &'static str,
    has_color: bool,
    has_normal: bool,
    has_roughness: bool,
    has_metallic: bool,
    has_occlusion: bool,
) -> SurfaceMaps {
    let base = format!("content/game/materials/{folder}");
    let file = |map: &str| format!("{base}/{prefix}{map}.{extension}");
    let color = has_color.then(|| asset_server.load(file("Color")));
    let normal = has_normal.then(|| asset_server.load(file("Normal")));
    let roughness = has_roughness.then(|| asset_server.load(file("Roughness")));
    let metallic = has_metallic.then(|| asset_server.load(file("Metalness")));
    let occlusion = has_occlusion.then(|| asset_server.load(file("AmbientOcclusion")));
    let mut merged = Image::new(
        bevy::render::render_resource::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        vec![255u8, 102, 0, 255],
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    merged.sampler = repeating_sampler();
    let merged = images.add(merged);
    SurfaceMaps {
        folder,
        extension,
        color,
        normal,
        roughness,
        metallic,
        occlusion,
        merged,
        merged_ready: false,
    }
}

pub fn setup_surfaces(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut library = SurfaceLibrary::default();
    library.surfaces.insert(
        components::BrickMaterial::Metal,
        load_surface(&asset_server, &mut images, "metal", "Metal", "jpg", false, true, true, true, true),
    );
    library.surfaces.insert(
        components::BrickMaterial::Rock,
        load_surface(&asset_server, &mut images, "rock", "Rock", "png", true, true, true, true, true),
    );
    library.surfaces.insert(
        components::BrickMaterial::Sand,
        load_surface(&asset_server, &mut images, "sand", "Sand", "png", true, true, true, false, true),
    );
    library.surfaces.insert(
        components::BrickMaterial::Snow,
        load_surface(&asset_server, &mut images, "snow", "Snow", "png", true, true, true, false, true),
    );
    library.surfaces.insert(
        components::BrickMaterial::WoodPlanks,
        load_surface(&asset_server, &mut images, "wood", "WoodPlanks", "png", true, true, true, false, true),
    );
    library.surfaces.insert(
        components::BrickMaterial::Grass,
        load_surface(&asset_server, &mut images, "grass", "Grass", "jpg", true, true, true, false, true),
    );
    library.surfaces.insert(
        components::BrickMaterial::Brick,
        load_surface(&asset_server, &mut images, "brick", "Brick", "jpg", true, true, true, false, true),
    );
    commands.insert_resource(library);
}

pub(crate) fn desaturate_albedo(image: &mut Image) {
    let Some(data) = image.data.as_mut() else { return };
    if data.len() % 4 != 0 {
        return;
    }
    let mut sum = 0u64;
    let mut count = 0u64;
    for px in data.chunks_exact_mut(4) {
        let luma = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32).round() as u8;
        px[0] = luma;
        px[1] = luma;
        px[2] = luma;
        sum += luma as u64;
        count += 1;
    }
    if count == 0 || sum == 0 {
        return;
    }
    let mean = sum as f32 / count as f32;
    if mean <= 0.0 {
        return;
    }
    let scale = 255.0 / mean;
    for px in data.chunks_exact_mut(4) {
        let lifted = (px[0] as f32 * scale).round().clamp(0.0, 255.0) as u8;
        px[0] = lifted;
        px[1] = lifted;
        px[2] = lifted;
    }
}

pub fn prepare_albedo_maps(
    library: Option<Res<SurfaceLibrary>>,
    mut images: ResMut<Assets<Image>>,
    mut prepared: Local<std::collections::HashSet<bevy::asset::AssetId<Image>>>,
) {
    let Some(library) = library else { return };
    for maps in library.surfaces.values() {
        let Some(color) = &maps.color else { continue };
        if prepared.contains(&color.id()) {
            continue;
        }
        let Some(image) = images.get_mut(color) else { continue };
        let image = image.into_inner();
        desaturate_albedo(image);
        image.sampler = repeating_sampler();
        studs::generate_mipmaps(image);
        prepared.insert(color.id());
    }
}

pub(crate) fn configure_repeating_image(handle: &Handle<Image>, images: &mut Assets<Image>) -> bool {
    let Some(mut image) = images.get_mut(handle) else {
        return false;
    };
    let image = image.into_inner();
    image.texture_descriptor.format = image.texture_descriptor.format.remove_srgb_suffix();
    image.sampler = repeating_sampler();
    studs::generate_mipmaps(image);
    true
}

pub fn configure_surface_samplers(
    library: Option<Res<SurfaceLibrary>>,
    mut images: ResMut<Assets<Image>>,
    mut configured: Local<bool>,
) {
    if *configured {
        return;
    }
    let Some(library) = library else { return };
    let mut ready = true;
    for maps in library.surfaces.values() {
        if let Some(normal) = &maps.normal {
            ready &= configure_repeating_image(normal, &mut images);
        }
        if let Some(roughness) = &maps.roughness {
            ready &= configure_repeating_image(roughness, &mut images);
        }
        if let Some(metallic) = &maps.metallic {
            ready &= configure_repeating_image(metallic, &mut images);
        }
        if let Some(occlusion) = &maps.occlusion {
            ready &= configure_repeating_image(occlusion, &mut images);
        }
    }
    if ready {
        *configured = true;
    }
}

fn surface_source_bytes(image: &Image) -> Option<(&[u8], u32, u32)> {
    let size = image.texture_descriptor.size;
    let bytes_per_pixel = image.texture_descriptor.format.block_copy_size(None)? as usize;
    if bytes_per_pixel != 4 {
        return None;
    }
    let data = image.data.as_ref()?;
    if data.len() < (size.width * size.height) as usize * bytes_per_pixel {
        return None;
    }
    Some((data.as_slice(), size.width, size.height))
}

fn merge_surface_entry(maps: &SurfaceMaps, images: &mut Assets<Image>) -> bool {
    let rough = maps.roughness.as_ref().and_then(|h| images.get(h));
    let metal = maps.metallic.as_ref().and_then(|h| images.get(h));
    let ao = maps.occlusion.as_ref().and_then(|h| images.get(h));
    if images.get(&maps.merged).is_none() {
        return false;
    }
    let mut out_w = u32::MAX;
    let mut out_h = u32::MAX;
    let mut present = false;
    for source in [rough, metal, ao].into_iter().flatten() {
        let Some((_, w, h)) = surface_source_bytes(source) else { return false };
        out_w = out_w.min(w);
        out_h = out_h.min(h);
        present = true;
    }
    if !present || out_w == 0 || out_w == u32::MAX || out_h == 0 || out_h == u32::MAX {
        return false;
    }
    let rough_data = rough.and_then(surface_source_bytes);
    let metal_data = metal.and_then(surface_source_bytes);
    let ao_data = ao.and_then(surface_source_bytes);
    let sample = |entry: Option<(&[u8], u32, u32)>, channel: usize, fallback: u8, x: u32, y: u32| -> u8 {
        let Some((data, w, h)) = entry else { return fallback };
        let sx = (x * w / out_w).min(w - 1) as usize;
        let sy = (y * h / out_h).min(h - 1) as usize;
        data[(sy * w as usize + sx) * 4 + channel]
    };
    let mut out = vec![0u8; (out_w * out_h * 4) as usize];
    for y in 0..out_h {
        for x in 0..out_w {
            let i = ((y * out_w + x) * 4) as usize;
            out[i] = sample(ao_data, 0, 255, x, y);
            out[i + 1] = sample(rough_data, 1, 102, x, y);
            out[i + 2] = sample(metal_data, 2, 0, x, y);
            out[i + 3] = 255;
        }
    }
    let Some(mut merged) = images.get_mut(&maps.merged) else { return false };
    merged.data = Some(out);
    merged.texture_descriptor.size.width = out_w;
    merged.texture_descriptor.size.height = out_h;
    merged.texture_descriptor.format = merged
        .texture_descriptor
        .format
        .remove_srgb_suffix();
    merged.sampler = repeating_sampler();
    studs::generate_mipmaps(merged.into_inner());
    true
}

pub fn merge_surface_maps(
    mut library: Option<ResMut<SurfaceLibrary>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(library) = library.as_deref_mut() else { return };
    for maps in library.surfaces.values_mut() {
        if !maps.merged_ready && merge_surface_entry(maps, &mut images) {
            maps.merged_ready = true;
        }
    }
}

fn with_surface_texture<E: bevy::pbr::MaterialExtension>(
    materials: &mut Assets<ExtendedMaterial<StandardMaterial, E>>,
    base: Handle<ExtendedMaterial<StandardMaterial, E>>,
    texture: Option<&SurfaceTexture>,
) -> Handle<ExtendedMaterial<StandardMaterial, E>> {
    if let Some(texture) = texture
        && let Some(mut material) = materials.get(&base).cloned()
    {
        texture.apply(&mut material.base);
        return materials.add(material);
    }
    base
}

pub(crate) fn sync_brick_materials(
    mut commands: Commands,
    mut cache: ResMut<BrickMaterialCache>,
    mut studs_materials: ResMut<Assets<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>,
    mut plain_materials: ResMut<
        Assets<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
    >,
    studs_assets: Res<studs::StudsAssets>,
    library: Option<Res<SurfaceLibrary>>,
    workspace_studs: Res<WorkspaceShowStuds>,
    mut last_workspace_studs: Local<Option<bool>>,
    mut removed_textures: RemovedComponents<SurfaceTexture>,
    bricks: Query<
        (
            Entity,
            &components::BrickColor,
            Option<&components::BrickShapeComponent>,
            Option<&components::BrickStuds>,
            Option<&components::BrickMaterial>,
            Option<&SurfaceTexture>,
            Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>,
            Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>>,
        ),
        With<components::Brick>,
    >,
    changed: Query<
        Entity,
        (
            With<components::Brick>,
            With<components::BrickColor>,
            Or<(
                Added<components::Brick>,
                Changed<components::BrickColor>,
                Changed<components::BrickShapeComponent>,
                Changed<components::BrickStuds>,
                Changed<components::BrickMaterial>,
                Changed<SurfaceTexture>,
            )>,
        ),
    >,
) {
    let workspace_changed = *last_workspace_studs != Some(workspace_studs.enabled);
    *last_workspace_studs = Some(workspace_studs.enabled);
    let show_studs = workspace_studs.enabled && !studs_shader_disabled_by_env();
    let library = library.as_deref();
    let mut update_material = |(entity, color, shape, studs, surface, texture, current_studs, current_plain): (
        Entity,
        &components::BrickColor,
        Option<&components::BrickShapeComponent>,
        Option<&components::BrickStuds>,
        Option<&components::BrickMaterial>,
        Option<&SurfaceTexture>,
        Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>,
        Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>>,
    )| {
        let surface = surface.copied().unwrap_or_default();
        if show_studs && studs.is_none_or(|studs| studs.enabled) {
            let shape = shape.map(|shape| shape.shape).unwrap_or_default();
            let handle = studs_material_for_color(
                &mut cache,
                &mut studs_materials,
                &studs_assets,
                library,
                surface,
                color.color,
                studs_style_for_shape(shape),
            );
            let handle = with_surface_texture(&mut studs_materials, handle, texture);
            if current_studs.is_none_or(|material| material.0.id() != handle.id()) {
                commands.entity(entity).try_insert(MeshMaterial3d(handle));
            }
            if current_plain.is_some() {
                commands.entity(entity).try_remove::<MeshMaterial3d<
                    ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>,
                >>();
            }
        } else {
            let handle = plain_material_for_color(
                &mut cache,
                &mut plain_materials,
                library,
                surface,
                color.color,
            );
            let handle = with_surface_texture(&mut plain_materials, handle, texture);
            if current_plain.is_none_or(|material| material.0.id() != handle.id()) {
                commands.entity(entity).try_insert(MeshMaterial3d(handle));
            }
            if current_studs.is_some() {
                commands.entity(entity).try_remove::<MeshMaterial3d<
                    ExtendedMaterial<StandardMaterial, studs::StudsExtension>,
                >>();
            }
        }
    };

    if workspace_changed {
        removed_textures.clear();
        bricks.iter().for_each(&mut update_material);
    } else {
        let dirty: bevy::ecs::entity::EntityHashSet =
            changed.iter().chain(removed_textures.read()).collect();
        bricks.iter_many(dirty).for_each(&mut update_material);
    }
}

pub fn sync_transparent_brick_shadow_receive(
    mut commands: Commands,
    query: Query<
        (Entity, &components::BrickColor, Option<&NotShadowReceiver>),
        (With<components::Brick>, Changed<components::BrickColor>),
    >,
) {
    for (entity, color, no_receive) in &query {
        let transparent = color.color.to_srgba().alpha < 1.0;
        if transparent && no_receive.is_none() {
            commands.entity(entity).insert(NotShadowReceiver);
        } else if !transparent && no_receive.is_some() {
            commands.entity(entity).remove::<NotShadowReceiver>();
        }
    }
}
