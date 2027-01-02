use std::fs::File;
use std::io::{BufWriter, Write};

use bevy::prelude::*;

use super::types::*;

fn write_u8(w: &mut impl Write, v: u8) -> std::io::Result<()> {
    w.write_all(&[v])
}

fn write_u16(w: &mut impl Write, v: u16) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_u32(w: &mut impl Write, v: u32) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_f32(w: &mut impl Write, v: f32) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_vec3(w: &mut impl Write, v: Vec3) -> std::io::Result<()> {
    write_f32(w, v.x)?;
    write_f32(w, v.y)?;
    write_f32(w, v.z)
}

fn write_quat(w: &mut impl Write, q: Quat) -> std::io::Result<()> {
    write_f32(w, q.x)?;
    write_f32(w, q.y)?;
    write_f32(w, q.z)?;
    write_f32(w, q.w)
}

fn write_string_u16(w: &mut impl Write, s: &str) -> std::io::Result<()> {
    let bytes = s.as_bytes();
    write_u16(w, bytes.len() as u16)?;
    w.write_all(bytes)
}

fn write_string_u32(w: &mut impl Write, s: &str) -> std::io::Result<()> {
    let bytes = s.as_bytes();
    write_u32(w, bytes.len() as u32)?;
    w.write_all(bytes)
}

fn write_transform(w: &mut impl Write, transform: &Transform) -> std::io::Result<()> {
    write_vec3(w, transform.translation)?;
    write_quat(w, transform.rotation)?;
    write_vec3(w, transform.scale)
}

fn write_settings(w: &mut impl Write, settings: &VrtxSettings, version: u32) -> std::io::Result<()> {
    w.write_all(&[
        if settings.ssao { 1 } else { 0 },
        0,
        if settings.bloom { 1 } else { 0 },
    ])?;
    if version >= 16 {
        write_u8(w, if settings.show_studs { 1 } else { 0 })?;
    }
    if version >= BEVEL_SETTINGS_VERSION {
        write_u8(w, u8::from(settings.disable_all_bevels))?;
    }
    Ok(())
}

fn write_lighting(w: &mut impl Write, lighting: &VrtxLighting) -> std::io::Result<()> {
    write_f32(w, lighting.time_of_day)?;
    write_f32(w, lighting.latitude)?;
    write_f32(w, lighting.sun_angular_radius)?;
    write_f32(w, lighting.moon_angular_radius)?;

    let srgba = lighting.night_ambient.to_srgba();
    write_f32(w, srgba.red)?;
    write_f32(w, srgba.green)?;
    write_f32(w, srgba.blue)?;
    write_f32(w, srgba.alpha)?;

    write_f32(w, lighting.star_density)?;
    write_f32(w, lighting.sun_illuminance)?;
    write_f32(w, lighting.moon_illuminance)?;
    write_f32(w, lighting.ambient_brightness)?;
    write_f32(w, lighting.fog_density)?;

    write_u8(w, if lighting.volumetric_clouds { 1 } else { 0 })?;
    write_f32(w, lighting.cloud_render_scale)?;
    write_u32(w, lighting.cloud_raymarch_steps)?;
    write_u32(w, lighting.cloud_shadow_steps)?;
    write_f32(w, lighting.planet_radius)?;
    write_f32(w, lighting.cloud_bottom_height)?;
    write_f32(w, lighting.cloud_top_height)?;
    write_f32(w, lighting.cloud_coverage)?;
    write_f32(w, lighting.cloud_density)?;
    write_f32(w, lighting.cloud_detail_strength)?;
    write_f32(w, lighting.cloud_base_edge_softness)?;
    write_f32(w, lighting.cloud_bottom_softness)?;
    write_f32(w, lighting.cloud_base_scale)?;
    write_f32(w, lighting.cloud_detail_scale)?;
    write_f32(w, lighting.cloud_shadow_step_size)?;
    write_f32(w, lighting.cloud_shadow_step_multiply)?;
    write_f32(w, lighting.cloud_forward_scattering_g)?;
    write_f32(w, lighting.cloud_backward_scattering_g)?;
    write_f32(w, lighting.cloud_scattering_lerp)?;
    write_f32(w, lighting.cloud_min_transmittance)?;
    write_f32(w, lighting.cloud_reprojection_strength)?;
    write_vec3(w, lighting.cloud_wind_velocity)
}

fn write_players(w: &mut impl Write, players: &VrtxPlayers) -> std::io::Result<()> {
    write_f32(w, players.speed)?;
    write_f32(w, players.jump_power)?;
    write_f32(w, players.gravity)?;
    write_f32(w, players.friction)?;
    write_f32(w, players.bounciness)?;
    let response_byte = match players.speed_response {
        crate::common::game::movement::SpeedResponse::Linear => 0u8,
        crate::common::game::movement::SpeedResponse::Exponential => 1u8,
    };
    write_u8(w, response_byte)
}

fn write_brick(w: &mut impl Write, brick: &VrtxBrick, version: u32) -> std::io::Result<()> {
    write_string_u16(w, &brick.name)?;
    write_transform(w, &brick.transform)?;

    let shape_val = brick.shape.to_u8();
    write_u8(w, shape_val)?;

    let srgba = brick.color.to_srgba();
    write_f32(w, srgba.red)?;
    write_f32(w, srgba.green)?;
    write_f32(w, srgba.blue)?;
    write_f32(w, srgba.alpha)?;

    write_u8(w, if brick.physics_enabled { 1 } else { 0 })?;
    write_f32(w, brick.bounciness)?;
    write_u8(w, if brick.player_can_collide { 1 } else { 0 })?;
    write_f32(w, brick.friction)?;
    write_f32(w, brick.gravity_scale)?;
    write_f32(w, brick.mass)?;

    if version >= 6 {
        write_u8(w, if brick.show_studs { 1 } else { 0 })?;
    }
    if version >= 15 {
        write_u8(w, brick.material.to_u8())?;
    }
    if version >= 17 {
        write_u8(w, u8::from(brick.spawn_location.is_some()))?;
        if let Some(spawn) = brick.spawn_location {
            write_u8(w, u8::from(spawn.enabled))?;
            w.write_all(&[1, 194, 0, 0, 0, 0, 0, 0])?;
        }
    }
    write_detectors(w, &brick.detectors, version)?;
    if version >= BEVEL_SETTINGS_VERSION {
        write_u8(w, u8::from(brick.disable_bevel))?;
    }
    Ok(())
}

fn write_script(w: &mut impl Write, script: &VrtxScript, version: u32) -> std::io::Result<()> {
    write_string_u16(w, &script.name)?;
    write_u8(w, script.script_type)?;
    write_string_u32(w, &script.code)?;

    if let Some(ref parent) = script.parent_name {
        write_string_u16(w, parent)?;
    } else {
        write_u16(w, 0)?;
    }

    if version >= 5 {
        write_u8(w, if script.enabled { 1 } else { 0 })?;
    }
    Ok(())
}

fn write_image(w: &mut impl Write, image: &VrtxImage, version: u32) -> std::io::Result<()> {
    write_string_u16(w, &image.name)?;
    write_u32(w, image.asset_id)?;

    if let Some(ref face) = image.face {
        write_string_u16(w, face)?;
    } else {
        write_u16(w, 0)?;
    }

    if let Some(ref parent) = image.parent_name {
        write_string_u16(w, parent)?;
    } else {
        write_u16(w, 0)?;
    }

    write_transform(w, &image.transform)?;
    if version >= IMAGE_BRICK_INDEX_VERSION {
        write_u32(w, image.parent_brick_index.unwrap_or(u32::MAX))?;
    }
    Ok(())
}

fn write_mesh(w: &mut impl Write, mesh: &VrtxMesh, version: u32) -> std::io::Result<()> {
    write_string_u16(w, &mesh.name)?;
    write_u32(w, mesh.asset_id)?;
    write_u8(w, if mesh.normalize { 1 } else { 0 })?;

    if let Some(ref parent) = mesh.parent_name {
        write_string_u16(w, parent)?;
    } else {
        write_u16(w, 0)?;
    }

    write_transform(w, &mesh.transform)?;

    write_u8(w, if mesh.physics_enabled { 1 } else { 0 })?;
    write_f32(w, mesh.bounciness)?;
    write_u8(w, if mesh.player_can_collide { 1 } else { 0 })?;
    write_f32(w, mesh.friction)?;
    write_f32(w, mesh.gravity_scale)?;
    write_f32(w, mesh.mass)?;
    write_detectors(w, &mesh.detectors, version)
}

fn write_detectors(w: &mut impl Write, detectors: &[VrtxDetector], version: u32) -> std::io::Result<()> {
    if version < DETECTORS_VERSION {
        return Ok(());
    }
    if detectors.is_empty() {
        return write_string_u32(w, "");
    }
    let json = serde_json::to_string(detectors).map_err(std::io::Error::other)?;
    write_string_u32(w, &json)
}

fn write_texture(w: &mut impl Write, texture: &VrtxTexture) -> std::io::Result<()> {
    write_string_u16(w, &texture.name)?;
    write_string_u16(w, &texture.id_string)?;

    if let Some(ref parent) = texture.parent_name {
        write_string_u16(w, parent)?;
    } else {
        write_u16(w, 0)?;
    }

    Ok(())
}

fn write_sound(w: &mut impl Write, sound: &VrtxSound) -> std::io::Result<()> {
    write_string_u16(w, &sound.name)?;
    write_u32(w, sound.asset_id)?;
    write_f32(w, sound.volume)?;
    write_f32(w, sound.speed)?;
    write_u8(w, if sound.looped { 1 } else { 0 })?;
    write_u8(w, if sound.replicate_time { 1 } else { 0 })?;
    write_u8(w, if sound.playing { 1 } else { 0 })?;
    write_u8(w, if sound.spatial { 1 } else { 0 })?;

    if let Some(ref parent) = sound.parent_name {
        write_string_u16(w, parent)?;
    } else {
        write_u16(w, 0)?;
    }

    write_transform(w, &sound.transform)
}

pub fn to_bytes(state: &VrtxFileState) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    write_state_to(&mut buf, state)?;
    Ok(buf)
}

fn write_state_to(mut writer: &mut impl Write, state: &VrtxFileState) -> std::io::Result<()> {
    writer.write_all(b"VRTX")?;
    write_u32(&mut writer, state.version)?;

    write_vec3(&mut writer, state.gravity)?;
    write_settings(&mut writer, &state.settings, state.version)?;
    write_vec3(&mut writer, state.camera_transform.translation)?;
    write_quat(&mut writer, state.camera_transform.rotation)?;

    write_u32(&mut writer, state.bricks.len() as u32)?;
    for brick in &state.bricks {
        write_brick(&mut writer, brick, state.version)?;
    }

    if state.version >= 4 {
        write_u32(&mut writer, state.scripts.len() as u32)?;
        for script in &state.scripts {
            write_script(&mut writer, script, state.version)?;
        }
    }

    if state.version >= 7 {
        write_lighting(&mut writer, &state.lighting)?;
    }

    if state.version >= 8 {
        write_u32(&mut writer, state.images.len() as u32)?;
        for image in &state.images {
            write_image(&mut writer, image, state.version)?;
        }
    }

    if state.version >= 9 {
        write_u32(&mut writer, state.meshes.len() as u32)?;
        for mesh in &state.meshes {
            write_mesh(&mut writer, mesh, state.version)?;
        }
    }

    if state.version >= 10 {
        write_u32(&mut writer, state.textures.len() as u32)?;
        for texture in &state.textures {
            write_texture(&mut writer, texture)?;
        }
    }

    if state.version >= 14 {
        write_u32(&mut writer, state.sounds.len() as u32)?;
        for sound in &state.sounds {
            write_sound(&mut writer, sound)?;
        }
    }

    if state.version >= 12 {
        write_players(&mut writer, &state.players)?;
    } else if state.version == 11 {
        write_f32(&mut writer, state.players.speed)?;
        write_f32(&mut writer, state.players.jump_power)?;
        write_f32(
            &mut writer,
            state.players.gravity / (186.9 * 0.28),
        )?;
        write_f32(&mut writer, state.players.friction)?;
        write_f32(&mut writer, state.players.bounciness)?;
    }

    if state.version >= TOOLS_VERSION {
        write_u32(writer, state.tools.len() as u32)?;
        for tool in &state.tools {
            write_string_u32(writer, &tool.name)?;
            write_transform(writer, &tool.transform)?;
            let flags = u8::from(tool.starter_pack) | (u8::from(tool.settings.disable_step_pickup) << 1) | (u8::from(!tool.settings.enabled) << 2);
            write_u8(writer, flags)?;
            write_u32(writer, tool.bricks.len() as u32)?;
            for part in &tool.bricks {
                write_brick(writer, part, state.version)?;
            }
            write_u32(writer, tool.meshes.len() as u32)?;
            for mesh in &tool.meshes {
                write_mesh(writer, mesh, state.version)?;
            }
            if state.version >= TOOL_GRIP_VERSION {
                write_transform(writer, &tool.settings.grip)?;
                write_u32(writer, tool.scripts.len() as u32)?;
                for script in &tool.scripts {
                    write_script(writer, script, state.version)?;
                }
            }
        }
    }

    writer.flush()?;
    Ok(())
}

pub fn save_to_file(state: &VrtxFileState, path: &str) -> std::io::Result<()> {
    let resolved = crate::common::core::assets::resolve_vrtx_path(path);
    if let Some(parent) = resolved.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = File::create(&resolved).or_else(|_| File::create(path))?;
    let mut writer = BufWriter::new(file);
    write_state_to(&mut writer, state)
}
