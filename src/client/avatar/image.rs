use super::store::MAX_PIXELS;
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType, TextureFormatPixelInfo as _,
};
use bevy::prelude::*;
use lightyear::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::client::player::animation::{AvatarAnimState, AvatarLimb, AvatarLimbKind, AvatarRig};
use crate::client::{CharacterVisualsSpawned, PlayerVisualChild, PlaytestState, is_playtesting};
use crate::common::core::assets::resolve_asset_path;
use crate::common::game::assets::meshdata::{build_bevy_mesh, load_obj_preserve_origin};
use crate::common::net::avatar::{
    AVATAR_MAX_ASSET_BYTES, AvatarAppearance, mesh_key, parse_key, texture_key,
};

pub(crate) fn decode_image(bytes: &[u8]) -> Option<Image> {
    for ext in ["png", "jpg", "webp", "gif"] {
        let Ok(img) = Image::from_buffer(
            bytes,
            ImageType::Extension(ext),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        ) else {
            continue;
        };
        let Some(mut fresh) = to_rgba8(img) else {
            continue;
        };
        fresh.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            ..default()
        });
        flip_y(&mut fresh);
        return Some(fresh);
    }
    None
}

pub fn decode_ui_image(bytes: &[u8]) -> Option<Image> {
    for ext in ["png", "jpg", "webp", "gif"] {
        let Ok(img) = Image::from_buffer(
            bytes,
            ImageType::Extension(ext),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        ) else {
            continue;
        };
        let Some(mut fresh) = to_rgba8(img) else {
            continue;
        };
        if let Some(ref mut data) = fresh.data {
            for pixel in data.chunks_exact_mut(4) {
                let alpha = pixel[3] as f32 / 255.0;
                pixel[0] = (pixel[0] as f32 * alpha) as u8;
                pixel[1] = (pixel[1] as f32 * alpha) as u8;
                pixel[2] = (pixel[2] as f32 * alpha) as u8;
            }
        }
        fresh.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            ..default()
        });
        return Some(fresh);
    }
    None
}

pub(crate) fn image_alpha_mode(img: &Image) -> AlphaMode {
    if img.texture_descriptor.format.pixel_size().ok() != Some(4) {
        return AlphaMode::Opaque;
    }
    let Some(data) = img.data.as_ref() else {
        return AlphaMode::Opaque;
    };
    let mut cutout = false;
    for pixel in data.chunks_exact(4) {
        match pixel[3] {
            255 => {}
            0 => cutout = true,
            _ => return AlphaMode::Blend,
        }
    }
    if cutout {
        AlphaMode::Mask(0.5)
    } else {
        AlphaMode::Opaque
    }
}

pub(crate) fn to_rgba8(mut img: Image) -> Option<Image> {
    use bevy::render::render_resource::{TextureDimension, TextureFormat};

    let size = img.texture_descriptor.size;
    if size.width == 0 || size.height == 0 || size.depth_or_array_layers != 1 {
        return None;
    }
    if img.texture_descriptor.dimension != TextureDimension::D2 {
        return None;
    }
    let pixels = size.width as usize * size.height as usize;
    if pixels == 0 || pixels > MAX_PIXELS {
        return None;
    }
    let data = img.data.as_ref()?;
    match img.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => {
            if data.len() != pixels * 4 {
                return None;
            }
            img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
            Some(img)
        }
        TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm => {
            if data.len() != pixels * 4 {
                return None;
            }
            if let Some(data) = img.data.as_mut() {
                for pix in data.chunks_exact_mut(4) {
                    pix.swap(0, 2);
                }
            }
            img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
            Some(img)
        }
        TextureFormat::Rgba16Unorm | TextureFormat::Rgba16Uint => {
            if data.len() != pixels * 8 {
                return None;
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for pix in data.chunks_exact(8) {
                let r = u16::from_le_bytes([pix[0], pix[1]]);
                let g = u16::from_le_bytes([pix[2], pix[3]]);
                let b = u16::from_le_bytes([pix[4], pix[5]]);
                let a = u16::from_le_bytes([pix[6], pix[7]]);
                out.push((r >> 8) as u8);
                out.push((g >> 8) as u8);
                out.push((b >> 8) as u8);
                out.push((a >> 8) as u8);
            }
            img.data = Some(out);
            img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
            Some(img)
        }
        TextureFormat::R16Uint | TextureFormat::R16Unorm => {
            if data.len() != pixels * 2 {
                return None;
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for pix in data.chunks_exact(2) {
                let gray = u16::from_le_bytes([pix[0], pix[1]]);
                let g = (gray >> 8) as u8;
                out.extend_from_slice(&[g, g, g, 255]);
            }
            img.data = Some(out);
            img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
            Some(img)
        }
        TextureFormat::Rg16Uint | TextureFormat::Rg16Unorm => {
            if data.len() != pixels * 4 {
                return None;
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for pix in data.chunks_exact(4) {
                let gray = u16::from_le_bytes([pix[0], pix[1]]);
                let alpha = u16::from_le_bytes([pix[2], pix[3]]);
                let g = (gray >> 8) as u8;
                out.extend_from_slice(&[g, g, g, (alpha >> 8) as u8]);
            }
            img.data = Some(out);
            img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
            Some(img)
        }
        TextureFormat::Rgba32Float => {
            if data.len() != pixels * 16 {
                return None;
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for pix in data.chunks_exact(16) {
                let r = f32::from_le_bytes([pix[0], pix[1], pix[2], pix[3]]);
                let g = f32::from_le_bytes([pix[4], pix[5], pix[6], pix[7]]);
                let b = f32::from_le_bytes([pix[8], pix[9], pix[10], pix[11]]);
                let a = f32::from_le_bytes([pix[12], pix[13], pix[14], pix[15]]);
                out.push((r.clamp(0.0, 1.0) * 255.0) as u8);
                out.push((g.clamp(0.0, 1.0) * 255.0) as u8);
                out.push((b.clamp(0.0, 1.0) * 255.0) as u8);
                out.push((a.clamp(0.0, 1.0) * 255.0) as u8);
            }
            img.data = Some(out);
            img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
            Some(img)
        }
        _ => None,
    }
}

pub(crate) fn flip_y(img: &mut Image) {
    let (w, h) = match img_size(img) {
        Some(size) => size,
        None => return,
    };
    if img.texture_descriptor.format.pixel_size().ok() != Some(4) {
        return;
    }
    if img.texture_descriptor.size.depth_or_array_layers != 1 {
        return;
    }
    let pixels = w as usize * h as usize;
    let Some(data) = img.data.as_ref() else {
        return;
    };
    if data.len() != pixels * 4 {
        return;
    }
    let Some(data) = img.data.as_mut() else {
        return;
    };
    let row = w as usize * 4;
    for y in 0..h as usize / 2 {
        let top = y * row;
        let bottom = (h as usize - 1 - y) * row;
        for x in 0..row {
            data.swap(top + x, bottom + x);
        }
    }
}

pub(crate) fn color_bytes(color: Color) -> [u8; 3] {
    let c = color.to_srgba();
    [
        (c.red.clamp(0.0, 1.0) * 255.0) as u8,
        (c.green.clamp(0.0, 1.0) * 255.0) as u8,
        (c.blue.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

pub(crate) fn img_size(img: &Image) -> Option<(u32, u32)> {
    let size = img.texture_descriptor.size;
    if size.width == 0 || size.height == 0 {
        return None;
    }
    Some((size.width, size.height))
}

pub(crate) fn make_image(w: u32, h: u32, data: Vec<u8>) -> Option<Image> {
    if w == 0 || h == 0 {
        return None;
    }
    let pixels = w as usize * h as usize;
    if pixels > MAX_PIXELS || data.len() != pixels * 4 {
        return None;
    }
    let mut img = Image::new(
        bevy::render::render_resource::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    Some(img)
}

pub(crate) fn is_rgba8(img: &Image, w: u32, h: u32) -> bool {
    if img.texture_descriptor.size.depth_or_array_layers != 1 {
        return false;
    }
    if img.texture_descriptor.format.pixel_size().ok() != Some(4) {
        return false;
    }
    let pixels = w as usize * h as usize;
    if pixels == 0 || pixels > MAX_PIXELS {
        return false;
    }
    img.data.as_ref().is_some_and(|d| d.len() == pixels * 4)
}

pub fn blend_over(overlay: &Image, base: Color) -> Option<Image> {
    let (w, h) = img_size(overlay)?;
    if !is_rgba8(overlay, w, h) {
        return None;
    }
    let data = overlay.data.as_ref()?;
    let flat = color_bytes(base);
    let mut out = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for pix in data.chunks_exact(4) {
        let a = pix[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let r = (pix[0] as f32 * a + flat[0] as f32 * inv) as u8;
        let g = (pix[1] as f32 * a + flat[1] as f32 * inv) as u8;
        let b = (pix[2] as f32 * a + flat[2] as f32 * inv) as u8;
        out.extend_from_slice(&[r, g, b, 255]);
    }
    make_image(w, h, out)
}

pub(crate) fn resize_rgba(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Option<Vec<u8>> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return None;
    }
    if (dst_w as usize) * (dst_h as usize) > MAX_PIXELS {
        return None;
    }
    if src.len() != (src_w as usize) * (src_h as usize) * 4 {
        return None;
    }
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
    for y in 0..dst_h {
        for x in 0..dst_w {
            let sx = ((x as u64 * src_w as u64) / dst_w.max(1) as u64)
                .min(src_w.saturating_sub(1) as u64) as usize;
            let sy = ((y as u64 * src_h as u64) / dst_h.max(1) as u64)
                .min(src_h.saturating_sub(1) as u64) as usize;
            let si = (sy * src_w as usize + sx) * 4;
            let di = (y as usize * dst_w as usize + x as usize) * 4;
            let (Some(s), Some(d)) = (src.get(si..si + 4), out.get_mut(di..di + 4)) else {
                return None;
            };
            d.copy_from_slice(s);
        }
    }
    Some(out)
}

pub fn blend_stack(base: Color, layers: &[&[u8]]) -> Option<Image> {
    if layers.len() == 1 {
        blend_over(&decode_image(layers[0])?, base)
    } else {
        let mut pics = Vec::with_capacity(layers.len());
        for bytes in layers {
            pics.push(decode_image(bytes)?);
        }
        blend_layers(base, &pics)
    }
}

pub(crate) fn blend_layers(base: Color, layers: &[Image]) -> Option<Image> {
    let first = layers.first()?;
    let (tw, th) = img_size(first)?;
    if !is_rgba8(first, tw, th) {
        return None;
    }
    let pixels = tw as usize * th as usize;
    if pixels == 0 || pixels > MAX_PIXELS {
        return None;
    }
    let flat = color_bytes(base);
    let mut out = Vec::with_capacity(pixels * 4);
    for _ in 0..pixels {
        out.push(flat[0]);
        out.push(flat[1]);
        out.push(flat[2]);
        out.push(255);
    }
    for layer in layers {
        let (w, h) = img_size(layer)?;
        if !is_rgba8(layer, w, h) {
            return None;
        }
        let data = layer.data.as_ref()?.clone();
        let data = if w == tw && h == th {
            data
        } else {
            resize_rgba(&data, w, h, tw, th)?
        };
        if data.len() != pixels * 4 {
            return None;
        }
        for i in 0..pixels {
            let pix = data.get(i * 4..i * 4 + 4)?;
            let a = pix[3] as f32 / 255.0;
            let inv = 1.0 - a;
            out[i * 4] = (pix[0] as f32 * a + out[i * 4] as f32 * inv) as u8;
            out[i * 4 + 1] = (pix[1] as f32 * a + out[i * 4 + 1] as f32 * inv) as u8;
            out[i * 4 + 2] = (pix[2] as f32 * a + out[i * 4 + 2] as f32 * inv) as u8;
        }
    }
    make_image(tw, th, out)
}

pub fn load_hat(bytes: &[u8]) -> Option<Mesh> {
    let data = load_obj_preserve_origin(bytes).ok()?;
    if data.positions.is_empty() {
        return None;
    }
    Some(build_bevy_mesh(&data))
}

pub(crate) fn body_mat(base: Color, texture: Option<Handle<Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color: if texture.is_some() {
            Color::WHITE
        } else {
            base
        },
        base_color_texture: texture,
        perceptual_roughness: 0.7,
        metallic: 0.0,
        reflectance: 0.5,
        ..default()
    }
}
