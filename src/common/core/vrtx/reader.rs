use std::fs::File;
use std::io::{BufReader, Read};

use bevy::prelude::*;

use super::godot::parse_godot_vrtx;
use super::types::*;

fn read_u8(r: &mut impl Read) -> std::io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_u16(r: &mut impl Read) -> std::io::Result<u16> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b)?;
    Ok(u16::from_le_bytes(b))
}

fn read_u32(r: &mut impl Read) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_f32(r: &mut impl Read) -> std::io::Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}

fn read_vec3(r: &mut impl Read) -> std::io::Result<Vec3> {
    Ok(Vec3::new(read_f32(r)?, read_f32(r)?, read_f32(r)?))
}

fn read_quat(r: &mut impl Read) -> std::io::Result<Quat> {
    Ok(Quat::from_xyzw(
        read_f32(r)?,
        read_f32(r)?,
        read_f32(r)?,
        read_f32(r)?,
    ))
}

fn read_string_u16(r: &mut impl Read) -> std::io::Result<String> {
    let len = read_u16(r)? as usize;
    let mut bytes = vec![0u8; len];
    r.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

fn read_string_u32(r: &mut impl Read) -> std::io::Result<String> {
    let len = u64::from(read_u32(r)?);
    let mut bytes = Vec::new();
    r.take(len).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

fn read_transform(r: &mut impl Read) -> std::io::Result<Transform> {
    Ok(Transform {
        translation: read_vec3(r)?,
        rotation: read_quat(r)?,
        scale: read_vec3(r)?,
    })
}

fn read_lighting(r: &mut impl Read) -> std::io::Result<VrtxLighting> {
    let time_of_day = read_f32(r)?;
    let latitude = read_f32(r)?;
    let sun_angular_radius = read_f32(r)?;
    let moon_angular_radius = read_f32(r)?;

    let night_ambient = Color::Srgba(Srgba::new(
        read_f32(r)?,
        read_f32(r)?,
        read_f32(r)?,
        read_f32(r)?,
    ));

    let star_density = read_f32(r)?;
    let sun_illuminance = read_f32(r)?;
    let moon_illuminance = read_f32(r)?;
    let ambient_brightness = read_f32(r)?;
    let fog_density = read_f32(r)?;

    let volumetric_clouds = read_u8(r)? != 0;
    let cloud_render_scale = read_f32(r)?;
    let cloud_raymarch_steps = read_u32(r)?;
    let cloud_shadow_steps = read_u32(r)?;
    let planet_radius = read_f32(r)?;
    let cloud_bottom_height = read_f32(r)?;
    let cloud_top_height = read_f32(r)?;
    let cloud_coverage = read_f32(r)?;
    let cloud_density = read_f32(r)?;
    let cloud_detail_strength = read_f32(r)?;
    let cloud_base_edge_softness = read_f32(r)?;
    let cloud_bottom_softness = read_f32(r)?;
    let cloud_base_scale = read_f32(r)?;
    let cloud_detail_scale = read_f32(r)?;
    let cloud_shadow_step_size = read_f32(r)?;
    let cloud_shadow_step_multiply = read_f32(r)?;
    let cloud_forward_scattering_g = read_f32(r)?;
    let cloud_backward_scattering_g = read_f32(r)?;
    let cloud_scattering_lerp = read_f32(r)?;
    let cloud_min_transmittance = read_f32(r)?;
    let cloud_reprojection_strength = read_f32(r)?;
    let cloud_wind_velocity = read_vec3(r)?;

    Ok(VrtxLighting {
        time_of_day,
        latitude,
        sun_angular_radius,
        moon_angular_radius,
        night_ambient,
        star_density,
        sun_illuminance,
        moon_illuminance,
        ambient_brightness,
        fog_density,
        volumetric_clouds,
        cloud_render_scale,
        cloud_raymarch_steps,
        cloud_shadow_steps,
        planet_radius,
        cloud_bottom_height,
        cloud_top_height,
        cloud_coverage,
        cloud_density,
        cloud_detail_strength,
        cloud_base_edge_softness,
        cloud_bottom_softness,
        cloud_base_scale,
        cloud_detail_scale,
        cloud_shadow_step_size,
        cloud_shadow_step_multiply,
        cloud_forward_scattering_g,
        cloud_backward_scattering_g,
        cloud_scattering_lerp,
        cloud_min_transmittance,
        cloud_reprojection_strength,
        cloud_wind_velocity,
    })
}

fn read_players_v12(r: &mut impl Read) -> std::io::Result<VrtxPlayers> {
    let speed = read_f32(r)?;
    let jump_power = read_f32(r)?;
    let gravity = read_f32(r)?;
    let friction = read_f32(r)?;
    let bounciness = read_f32(r)?;
    let speed_response = match read_u8(r)? {
        1 => crate::common::game::movement::SpeedResponse::Exponential,
        _ => crate::common::game::movement::SpeedResponse::Linear,
    };
    Ok(VrtxPlayers {
        speed,
        jump_power,
        gravity,
        speed_response,
        friction,
        bounciness,
    })
}

fn read_players_v11(r: &mut impl Read) -> std::io::Result<VrtxPlayers> {
    let speed = read_f32(r)?;
    let jump_power = read_f32(r)?;
    let gravity_scale = read_f32(r)?;
    let friction = read_f32(r)?;
    let bounciness = read_f32(r)?;
    Ok(VrtxPlayers {
        speed,
        jump_power,
        gravity: gravity_scale * 186.9 * 0.28,
        speed_response: crate::common::game::movement::SpeedResponse::Linear,
        friction,
        bounciness,
    })
}

fn read_brick(r: &mut impl Read, version: u32) -> std::io::Result<VrtxBrick> {
    let name = read_string_u16(r)?;
    let transform = read_transform(r)?;

    let shape_byte = read_u8(r)?;
    let shape =
        crate::common::game::bricks::components::BrickShape::from_u8(shape_byte).ok_or_else(
            || {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Invalid brick shape enum value",
                )
            },
        )?;

    let color = Color::Srgba(Srgba::new(
        read_f32(r)?,
        read_f32(r)?,
        read_f32(r)?,
        read_f32(r)?,
    ));
    let physics_enabled = read_u8(r)? != 0;
    let bounciness = read_f32(r)?;

    let player_can_collide = if version >= 2 { read_u8(r)? != 0 } else { true };

    let (friction, gravity_scale, mass) = if version >= 3 {
        (read_f32(r)?, read_f32(r)?, read_f32(r)?)
    } else {
        (0.3, 1.0, 1.0)
    };

    let show_studs = if version >= 6 { read_u8(r)? != 0 } else { true };

    let material = if version >= 15 {
        let material_byte = read_u8(r)?;
        crate::common::game::bricks::components::BrickMaterial::from_u8(material_byte)
            .unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic)
    } else {
        crate::common::game::bricks::components::BrickMaterial::SmoothPlastic
    };

    let spawn_location = if version >= 17 && read_u8(r)? != 0 {
        let enabled = read_u8(r)? != 0;
        r.read_exact(&mut [0; 8])?;
        Some(crate::common::game::bricks::components::SpawnLocation { enabled })
    } else {
        None
    };

    Ok(VrtxBrick {
        detectors: read_detectors(r, version)?,
        spawn_location,
        name,
        transform,
        shape,
        color,
        physics_enabled,
        bounciness,
        player_can_collide,
        friction,
        gravity_scale,
        mass,
        show_studs,
        disable_bevel: version >= BEVEL_SETTINGS_VERSION && read_u8(r)? != 0,
        material,
    })
}

fn read_script(r: &mut impl Read, version: u32) -> std::io::Result<VrtxScript> {
    let name = read_string_u16(r)?;
    let script_type = read_u8(r)?;
    let code = read_string_u32(r)?;

    let p_len = read_u16(r)? as usize;
    let parent_name = if p_len > 0 {
        let mut p_bytes = vec![0u8; p_len];
        r.read_exact(&mut p_bytes)?;
        Some(String::from_utf8(p_bytes).unwrap_or_default())
    } else {
        None
    };

    let enabled = if version >= 5 { read_u8(r)? != 0 } else { true };

    Ok(VrtxScript {
        name,
        script_type,
        code,
        parent_name,
        enabled,
    })
}

fn read_image(r: &mut impl Read, version: u32) -> std::io::Result<VrtxImage> {
    let name = read_string_u16(r)?;
    let asset_id = read_u32(r)?;

    let f_len = read_u16(r)? as usize;
    let face = if f_len > 0 {
        let mut f_bytes = vec![0u8; f_len];
        r.read_exact(&mut f_bytes)?;
        Some(String::from_utf8(f_bytes).unwrap_or_default())
    } else {
        None
    };

    let p_len = read_u16(r)? as usize;
    let parent_name = if p_len > 0 {
        let mut p_bytes = vec![0u8; p_len];
        r.read_exact(&mut p_bytes)?;
        Some(String::from_utf8(p_bytes).unwrap_or_default())
    } else {
        None
    };

    let transform = read_transform(r)?;

    let parent_brick_index = if version >= IMAGE_BRICK_INDEX_VERSION {
        let index = read_u32(r)?;
        (index != u32::MAX).then_some(index)
    } else {
        None
    };

    Ok(VrtxImage {
        name,
        asset_id,
        face,
        parent_name,
        parent_brick_index,
        transform,
    })
}

fn read_mesh(r: &mut impl Read, version: u32) -> std::io::Result<VrtxMesh> {
    let name = read_string_u16(r)?;
    let asset_id = read_u32(r)?;
    let normalize = read_u8(r)? != 0;

    let p_len = read_u16(r)? as usize;
    let parent_name = if p_len > 0 {
        let mut p_bytes = vec![0u8; p_len];
        r.read_exact(&mut p_bytes)?;
        Some(String::from_utf8(p_bytes).unwrap_or_default())
    } else {
        None
    };

    let transform = read_transform(r)?;

    let physics_enabled = read_u8(r)? != 0;
    let bounciness = read_f32(r)?;
    let player_can_collide = read_u8(r)? != 0;
    let friction = read_f32(r)?;
    let gravity_scale = read_f32(r)?;
    let mass = read_f32(r)?;

    Ok(VrtxMesh {
        detectors: read_detectors(r, version)?,
        name,
        asset_id,
        normalize,
        parent_name,
        transform,
        physics_enabled,
        bounciness,
        player_can_collide,
        friction,
        gravity_scale,
        mass,
    })
}

fn read_detectors(r: &mut impl Read, version: u32) -> std::io::Result<Vec<VrtxDetector>> {
    if version < DETECTORS_VERSION {
        return Ok(Vec::new());
    }
    let json = read_string_u32(r)?;
    if json.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&json).map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
}

fn read_texture(r: &mut impl Read) -> std::io::Result<VrtxTexture> {
    let name = read_string_u16(r)?;
    let id_string = read_string_u16(r)?;

    let p_len = read_u16(r)? as usize;
    let parent_name = if p_len > 0 {
        let mut p_bytes = vec![0u8; p_len];
        r.read_exact(&mut p_bytes)?;
        Some(String::from_utf8(p_bytes).unwrap_or_default())
    } else {
        None
    };

    Ok(VrtxTexture {
        name,
        id_string,
        parent_name,
    })
}

fn read_sound(r: &mut impl Read) -> std::io::Result<VrtxSound> {
    let name = read_string_u16(r)?;
    let asset_id = read_u32(r)?;
    let volume = read_f32(r)?;
    let speed = read_f32(r)?;
    let looped = read_u8(r)? != 0;
    let replicate_time = read_u8(r)? != 0;
    let playing = read_u8(r)? != 0;
    let spatial = read_u8(r)? != 0;

    let p_len = read_u16(r)? as usize;
    let parent_name = if p_len > 0 {
        let mut p_bytes = vec![0u8; p_len];
        r.read_exact(&mut p_bytes)?;
        Some(String::from_utf8(p_bytes).unwrap_or_default())
    } else {
        None
    };

    let transform = read_transform(r)?;

    Ok(VrtxSound {
        name,
        asset_id,
        volume,
        speed,
        looped,
        replicate_time,
        playing,
        spatial,
        parent_name,
        transform,
    })
}

fn read_v1_header(r: &mut impl Read, version: u32) -> std::io::Result<(Vec3, VrtxSettings, Transform, u32)> {
    let gravity = read_vec3(r)?;
    let mut settings_bytes = [0u8; 3];
    r.read_exact(&mut settings_bytes)?;
    let [ssao, _, bloom] = settings_bytes;
    let show_studs = if version >= 16 { read_u8(r)? != 0 } else { true };
    let settings = VrtxSettings {
        ssao: ssao != 0,
        bloom: bloom != 0,
        show_studs,
        disable_all_bevels: version >= BEVEL_SETTINGS_VERSION && read_u8(r)? != 0,
    };

    let camera_transform = Transform {
        translation: read_vec3(r)?,
        rotation: read_quat(r)?,
        scale: Vec3::ONE,
    };

    let count = read_u32(r)?;
    Ok((gravity, settings, camera_transform, count))
}

pub fn load_from_file(path: &str) -> std::io::Result<VrtxFileState> {
    debug!("load_from_file: Attempting to open file: {}", path);
    let resolved = crate::common::core::assets::resolve_vrtx_path(path);
    let mut file = File::open(&resolved).or_else(|_| File::open(path))?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    debug!("load_from_file: Read {} bytes from {}", data.len(), path);

    load_from_bytes(&data)
}

pub fn load_from_bytes(data: &[u8]) -> std::io::Result<VrtxFileState> {
    if data.len() >= 4 && &data[0..4] == b"VRTX" {
        let mut reader = BufReader::new(&data[4..]);
        let version = read_u32(&mut reader)?;
        debug!("load_from_file: VRTX format version is {}", version);

        if version > FORMAT_VERSION {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Unsupported .VRTX file version",
            ));
        }

        let (gravity, settings, camera_transform, count) = if version >= 1 {
            read_v1_header(&mut reader, version)?
        } else if version == 0 {
            let gravity = read_vec3(&mut reader)?;
            let settings = VrtxSettings {
                ssao: false,
                bloom: true,
                show_studs: true,
                disable_all_bevels: false,
            };
            let camera_transform =
                Transform::from_xyz(-10.0, 10.0, -10.0).looking_at(Vec3::ZERO, Vec3::Y);
            let count = read_u32(&mut reader)?;
            (gravity, settings, camera_transform, count)
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Unsupported .VRTX file version",
            ));
        };

        debug!("load_from_file: Expecting {} bricks", count);
        let mut bricks = Vec::new();
        for _ in 0..count {
            bricks.push(read_brick(&mut reader, version)?);
        }

        let mut scripts = Vec::new();
        if version >= 4 {
            let script_count = read_u32(&mut reader)?;
            for _ in 0..script_count {
                scripts.push(read_script(&mut reader, version)?);
            }
        }

        let lighting = if version >= 7 {
            read_lighting(&mut reader)?
        } else {
            VrtxLighting::default()
        };

        let mut images = Vec::new();
        if version >= 8 {
            let image_count = read_u32(&mut reader)?;
            for _ in 0..image_count {
                images.push(read_image(&mut reader, version)?);
            }
        }

        let mut meshes = Vec::new();
        if version >= 9 {
            let mesh_count = read_u32(&mut reader)?;
            for _ in 0..mesh_count {
                meshes.push(read_mesh(&mut reader, version)?);
            }
        }

        let mut textures = Vec::new();
        if version >= 10 {
            let texture_count = read_u32(&mut reader)?;
            for _ in 0..texture_count {
                textures.push(read_texture(&mut reader)?);
            }
        }

        let mut sounds = Vec::new();
        if version >= 14 {
            let sound_count = read_u32(&mut reader)?;
            for _ in 0..sound_count {
                sounds.push(read_sound(&mut reader)?);
            }
        }

        let players = if version >= 12 {
            read_players_v12(&mut reader)?
        } else if version == 11 {
            read_players_v11(&mut reader)?
        } else {
            VrtxPlayers::default()
        };

        let mut tools = Vec::new();
        if version >= TOOLS_VERSION {
            for _ in 0..read_u32(&mut reader)? {
                let name = read_string_u32(&mut reader)?;
                let transform = read_transform(&mut reader)?;
                let flags = read_u8(&mut reader)?;

                let bricks = (0..read_u32(&mut reader)?)
                    .map(|_| read_brick(&mut reader, version))
                    .collect::<std::io::Result<_>>()?;
                let meshes = (0..read_u32(&mut reader)?)
                    .map(|_| read_mesh(&mut reader, version))
                    .collect::<std::io::Result<_>>()?;
                let mut settings = crate::common::game::tools::Tool {
                    disable_step_pickup: flags & 2 != 0,
                    ..default()
                };
                let mut scripts = Vec::new();
                if version >= TOOL_GRIP_VERSION {
                    settings.enabled = flags & 4 == 0;
                    settings.grip = read_transform(&mut reader)?;
                    settings.grip.scale = Vec3::ONE;
                    for _ in 0..read_u32(&mut reader)? {
                        scripts.push(read_script(&mut reader, version)?);
                    }
                }
                tools.push(VrtxTool { name, transform, settings, starter_pack: flags & 1 != 0, bricks, meshes, scripts });
            }
        }

        debug!(
            "load_from_file: Successfully parsed {} bricks, {} scripts, {} images, {} meshes, {} textures and {} sounds from standard VRTX file",
            bricks.len(),
            scripts.len(),
            images.len(),
            meshes.len(),
            textures.len(),
            sounds.len()
        );
        Ok(VrtxFileState {
            version,
            gravity,
            settings,
            lighting,
            players,
            camera_transform,
            bricks,
            tools,
            scripts,
            images,
            meshes,
            textures,
            sounds,
        })
    } else if data.len() >= 4 && &data[0..4] == b"GCPF" {
        debug!("load_from_file: Detected legacy GCPF (Godot) file format");
        let decompressed = super::godot::decompress_gcpf_file(data)?;
        debug!(
            "load_from_file: Successfully decompressed GCPF file into {} bytes",
            decompressed.len()
        );
        let parsed_state = parse_godot_vrtx(&decompressed)?;
        debug!(
            "load_from_file: Successfully parsed Godot VRTX map with {} bricks",
            parsed_state.bricks.len()
        );
        Ok(parsed_state)
    } else {
        error!("load_from_file: Unknown or invalid file signature");
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Unknown or invalid file signature",
        ))
    }
}
