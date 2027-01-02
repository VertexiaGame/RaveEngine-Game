use super::*;
use bevy::prelude::*;

static TEMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn temp_path(name: &str) -> String {
    let salt = TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir()
        .join(format!(
            "vrtx_test_{}_{}_{}.vrtx",
            std::process::id(),
            salt,
            name
        ))
        .display()
        .to_string()
}

fn round_trip(state: &VrtxFileState) -> VrtxFileState {
    let path = temp_path("roundtrip");
    state.save_to_file(&path).expect("save should succeed");
    let loaded = VrtxFileState::load_from_file(&path).expect("load should succeed");
    let _ = std::fs::remove_file(&path);
    loaded
}

fn assert_f32_eq(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-4, "f32 mismatch: {a} != {b}");
}

fn assert_vec3_eq(a: Vec3, b: Vec3) {
    assert_f32_eq(a.x, b.x);
    assert_f32_eq(a.y, b.y);
    assert_f32_eq(a.z, b.z);
}

fn assert_transform_eq(a: &Transform, b: &Transform) {
    assert_vec3_eq(a.translation, b.translation);
    assert_f32_eq(a.rotation.x, b.rotation.x);
    assert_f32_eq(a.rotation.y, b.rotation.y);
    assert_f32_eq(a.rotation.z, b.rotation.z);
    assert_f32_eq(a.rotation.w, b.rotation.w);
    assert_vec3_eq(a.scale, b.scale);
}

fn assert_lighting_eq(a: &VrtxLighting, b: &VrtxLighting) {
    assert_f32_eq(a.time_of_day, b.time_of_day);
    assert_f32_eq(a.latitude, b.latitude);
    assert_f32_eq(a.sun_angular_radius, b.sun_angular_radius);
    assert_f32_eq(a.moon_angular_radius, b.moon_angular_radius);
    assert_f32_eq(a.star_density, b.star_density);
    assert_f32_eq(a.sun_illuminance, b.sun_illuminance);
    assert_f32_eq(a.moon_illuminance, b.moon_illuminance);
    assert_f32_eq(a.ambient_brightness, b.ambient_brightness);
    assert_f32_eq(a.fog_density, b.fog_density);
    assert_eq!(a.volumetric_clouds, b.volumetric_clouds);
    assert_f32_eq(a.cloud_render_scale, b.cloud_render_scale);
    assert_eq!(a.cloud_raymarch_steps, b.cloud_raymarch_steps);
    assert_eq!(a.cloud_shadow_steps, b.cloud_shadow_steps);
    assert_f32_eq(a.planet_radius, b.planet_radius);
    assert_f32_eq(a.cloud_bottom_height, b.cloud_bottom_height);
    assert_f32_eq(a.cloud_top_height, b.cloud_top_height);
    assert_f32_eq(a.cloud_coverage, b.cloud_coverage);
    assert_f32_eq(a.cloud_density, b.cloud_density);
    assert_f32_eq(a.cloud_detail_strength, b.cloud_detail_strength);
    assert_f32_eq(a.cloud_base_edge_softness, b.cloud_base_edge_softness);
    assert_f32_eq(a.cloud_bottom_softness, b.cloud_bottom_softness);
    assert_f32_eq(a.cloud_base_scale, b.cloud_base_scale);
    assert_f32_eq(a.cloud_detail_scale, b.cloud_detail_scale);
    assert_f32_eq(a.cloud_shadow_step_size, b.cloud_shadow_step_size);
    assert_f32_eq(a.cloud_shadow_step_multiply, b.cloud_shadow_step_multiply);
    assert_f32_eq(a.cloud_forward_scattering_g, b.cloud_forward_scattering_g);
    assert_f32_eq(a.cloud_backward_scattering_g, b.cloud_backward_scattering_g);
    assert_f32_eq(a.cloud_scattering_lerp, b.cloud_scattering_lerp);
    assert_f32_eq(a.cloud_min_transmittance, b.cloud_min_transmittance);
    assert_f32_eq(a.cloud_reprojection_strength, b.cloud_reprojection_strength);
    assert_vec3_eq(a.cloud_wind_velocity, b.cloud_wind_velocity);
    assert_eq!(a.night_ambient, b.night_ambient);
}

fn assert_players_eq(a: &VrtxPlayers, b: &VrtxPlayers) {
    assert_f32_eq(a.speed, b.speed);
    assert_f32_eq(a.jump_power, b.jump_power);
    assert_f32_eq(a.gravity, b.gravity);
    assert_eq!(a.speed_response, b.speed_response);
    assert_f32_eq(a.friction, b.friction);
    assert_f32_eq(a.bounciness, b.bounciness);
}

fn sample_state() -> VrtxFileState {
    VrtxFileState {
        version: FORMAT_VERSION,
        gravity: Vec3::new(0.0, -52.332, 0.0),
        settings: VrtxSettings {
            ssao: true,
            bloom: true,
            show_studs: false,
            disable_all_bevels: false,
        },
        lighting: VrtxLighting {
            time_of_day: 9.75,
            latitude: 33.0,
            sun_angular_radius: 0.04,
            moon_angular_radius: 0.025,
            night_ambient: Color::srgb(0.2, 0.3, 0.5),
            star_density: 0.3,
            sun_illuminance: 9500.0,
            moon_illuminance: 250.0,
            ambient_brightness: 1.4,
            fog_density: 0.6,
            volumetric_clouds: false,
            cloud_render_scale: 0.75,
            cloud_raymarch_steps: 24,
            cloud_shadow_steps: 12,
            planet_radius: 3_000_000.0,
            cloud_bottom_height: 800.0,
            cloud_top_height: 1800.0,
            cloud_coverage: 0.6,
            cloud_density: 0.05,
            cloud_detail_strength: 0.4,
            cloud_base_edge_softness: 0.2,
            cloud_bottom_softness: 0.5,
            cloud_base_scale: 2.0,
            cloud_detail_scale: 55.0,
            cloud_shadow_step_size: 20.0,
            cloud_shadow_step_multiply: 1.5,
            cloud_forward_scattering_g: 0.7,
            cloud_backward_scattering_g: -0.1,
            cloud_scattering_lerp: 0.6,
            cloud_min_transmittance: 0.2,
            cloud_reprojection_strength: 0.8,
            cloud_wind_velocity: Vec3::new(-3.0, 0.0, 5.0),
        },
        players: VrtxPlayers {
            speed: 16.0 * 0.28,
            jump_power: 50.0 * 0.28,
            gravity: 186.9 * 0.28,
            speed_response: crate::common::game::movement::SpeedResponse::Exponential,
            friction: 0.35,
            bounciness: 0.1,
        },
        camera_transform: Transform::from_xyz(3.0, 7.0, -2.0).with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            0.5,
            -0.3,
            0.1,
        )),
        tools: Vec::new(),
        bricks: vec![
            VrtxBrick {
                detectors: Vec::new(),
                spawn_location: None,
                name: "Baseplate".to_string(),
                transform: Transform::from_xyz(0.0, -0.14, 0.0)
                    .with_scale(Vec3::new(25.0, 1.0, 50.0)),
                shape: crate::common::game::bricks::components::BrickShape::Block,
                color: Color::Srgba(Srgba::new(0.22, 0.52, 0.28, 1.0)),
                physics_enabled: false,
                bounciness: 0.1,
                player_can_collide: true,
                friction: 0.9,
                gravity_scale: 0.5,
                mass: 12.0,
                show_studs: true,
                disable_bevel: false,
                material: crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
            },
            VrtxBrick {
                detectors: Vec::new(),
                spawn_location: None,
                name: "Ball".to_string(),
                transform: Transform::from_xyz(1.0, 2.0, 3.0)
                    .with_rotation(Quat::from_rotation_y(1.25)),
                shape: crate::common::game::bricks::components::BrickShape::Sphere,
                color: Color::srgba(1.0, 0.1, 0.2, 0.5),
                physics_enabled: true,
                bounciness: 0.7,
                player_can_collide: false,
                friction: 0.2,
                gravity_scale: 2.0,
                mass: 3.5,
                show_studs: false,
                disable_bevel: false,
                material: crate::common::game::bricks::components::BrickMaterial::Metal,
            },
        ],
        scripts: vec![
            VrtxScript {
                name: "Main".to_string(),
                script_type: 0,
                code: "print('hello')".to_string(),
                parent_name: None,
                enabled: true,
            },
            VrtxScript {
                name: "ChildScript".to_string(),
                script_type: 1,
                code: "local a = 1".to_string(),
                parent_name: Some("Baseplate".to_string()),
                enabled: false,
            },
            VrtxScript {
                name: "Shared".to_string(),
                script_type: 2,
                code: "return {} ".repeat(50),
                parent_name: Some("Ball".to_string()),
                enabled: true,
            },
        ],
        images: vec![
            VrtxImage {
                name: "Poster".to_string(),
                asset_id: 123,
                face: None,
                parent_name: None,
                parent_brick_index: None,
                transform: Transform::from_xyz(4.0, 1.5, 2.0).with_scale(Vec3::new(2.0, 2.0, 0.01)),
            },
            VrtxImage {
                name: "Decal".to_string(),
                asset_id: 456,
                face: Some("top".to_string()),
                parent_name: Some("Baseplate".to_string()),
                parent_brick_index: None,
                transform: Transform::from_xyz(0.0, 0.5, 0.0),
            },
        ],
        meshes: vec![
            VrtxMesh {
                detectors: Vec::new(),
                name: "Chair".to_string(),
                asset_id: 789,
                normalize: false,
                parent_name: None,
                transform: Transform::from_xyz(2.0, 3.0, 4.0).with_scale(Vec3::splat(0.5)),
                physics_enabled: true,
                bounciness: 0.2,
                player_can_collide: true,
                friction: 0.6,
                gravity_scale: 1.5,
                mass: 8.0,
            },
            VrtxMesh {
                detectors: Vec::new(),
                name: "Rocks".to_string(),
                asset_id: 321,
                normalize: true,
                parent_name: Some("Baseplate".to_string()),
                transform: Transform::from_xyz(-2.0, 0.0, 1.0),
                physics_enabled: false,
                bounciness: 0.0,
                player_can_collide: false,
                friction: 0.9,
                gravity_scale: 0.0,
                mass: 100.0,
            },
        ],
        textures: vec![
            VrtxTexture {
                name: "Texture".to_string(),
                id_string: "mesh/789".to_string(),
                parent_name: Some("Chair".to_string()),
            },
            VrtxTexture {
                name: "CustomSkin".to_string(),
                id_string: "image/42".to_string(),
                parent_name: Some("Chair".to_string()),
            },
        ],
        sounds: vec![VrtxSound {
            name: "Theme".to_string(),
            asset_id: 777,
            volume: 80.0,
            speed: 1.25,
            looped: true,
            replicate_time: true,
            playing: true,
            spatial: false,
            parent_name: None,
            transform: Transform::from_xyz(1.0, 2.0, 3.0),
        }],
    }
}

#[test]
fn bricks_round_trip_preserves_all_properties() {
    let state = sample_state();
    let loaded = round_trip(&state);

    assert_eq!(loaded.bricks.len(), 2);
    let (b0, b1) = (&loaded.bricks[0], &loaded.bricks[1]);
    assert_eq!(b0.name, "Baseplate");
    assert_transform_eq(&b0.transform, &state.bricks[0].transform);
    assert_eq!(
        b0.shape,
        crate::common::game::bricks::components::BrickShape::Block
    );
    assert_eq!(b0.color, state.bricks[0].color);
    assert_eq!(b0.physics_enabled, false);
    assert_f32_eq(b0.bounciness, 0.1);
    assert_eq!(b0.player_can_collide, true);
    assert_f32_eq(b0.friction, 0.9);
    assert_f32_eq(b0.gravity_scale, 0.5);
    assert_f32_eq(b0.mass, 12.0);
    assert_eq!(b0.show_studs, true);
    assert_eq!(
        b0.material,
        crate::common::game::bricks::components::BrickMaterial::SmoothPlastic
    );

    assert_eq!(b1.name, "Ball");
    assert_eq!(
        b1.shape,
        crate::common::game::bricks::components::BrickShape::Sphere
    );
    assert_transform_eq(&b1.transform, &state.bricks[1].transform);
    assert_eq!(b1.color, state.bricks[1].color);
    assert_eq!(b1.physics_enabled, true);
    assert_f32_eq(b1.bounciness, 0.7);
    assert_eq!(b1.player_can_collide, false);
    assert_f32_eq(b1.friction, 0.2);
    assert_f32_eq(b1.gravity_scale, 2.0);
    assert_f32_eq(b1.mass, 3.5);
    assert_eq!(b1.show_studs, false);
    assert_eq!(
        b1.material,
        crate::common::game::bricks::components::BrickMaterial::Metal
    );
}

#[test]
fn spawn_location_round_trip_preserves_settings_and_legacy_bricks() {
    use crate::common::game::bricks::components::SpawnLocation;
    let mut state = sample_state();
    let spawn = SpawnLocation { enabled: false };
    state.bricks[0].spawn_location = Some(spawn);
    let loaded = round_trip(&state);
    assert_eq!(loaded.bricks[0].spawn_location, Some(spawn));
    assert_eq!(loaded.bricks[1].spawn_location, None);

    state.version = 16;
    state.bricks[0].spawn_location = None;
    let legacy = round_trip(&state);
    assert!(legacy.bricks.iter().all(|brick| brick.spawn_location.is_none()));
    assert_eq!(legacy.bricks[1].shape, state.bricks[1].shape);
}

#[test]
fn authored_tools_round_trip_with_mixed_geometry_and_legacy_maps_stay_readable() {
    let mut state = sample_state();
    let mut tool = crate::common::game::tools::new_tool(Transform::from_xyz(2.0, 3.0, 4.0), true);
    tool.settings.disable_step_pickup = true;
    tool.settings.enabled = false;
    tool.settings.grip = Transform::from_xyz(0.1, 0.2, 0.3).with_rotation(Quat::from_rotation_y(0.75));
    tool.scripts.push(VrtxScript {
        name: "Use".into(), script_type: 0, code: "print('tool')".into(), parent_name: None, enabled: true,
    });
    tool.bricks[0].transform.translation = Vec3::new(0.1, 0.3, -0.2);
    let mut mesh = state.meshes[0].clone();
    mesh.parent_name = None;
    tool.meshes.push(mesh);
    state.tools = vec![tool.clone()];
    assert_eq!(round_trip(&state).tools, vec![tool]);

    state.version = 19;
    let legacy = round_trip(&state);
    assert!(legacy.tools[0].starter_pack);
    assert!(legacy.tools[0].settings.enabled);
    assert_eq!(legacy.tools[0].settings.grip, Transform::IDENTITY);
    assert!(legacy.tools[0].scripts.is_empty());

    state.version = 18;
    assert!(round_trip(&state).tools.is_empty());
}

#[test]
fn scripts_round_trip_preserves_all_properties() {
    let state = sample_state();
    let loaded = round_trip(&state);

    assert_eq!(loaded.scripts.len(), 3);
    assert_eq!(loaded.scripts[0].name, "Main");
    assert_eq!(loaded.scripts[0].script_type, 0);
    assert_eq!(loaded.scripts[0].code, "print('hello')");
    assert_eq!(loaded.scripts[0].parent_name, None);
    assert_eq!(loaded.scripts[0].enabled, true);

    assert_eq!(loaded.scripts[1].name, "ChildScript");
    assert_eq!(loaded.scripts[1].script_type, 1);
    assert_eq!(loaded.scripts[1].parent_name, Some("Baseplate".to_string()));
    assert_eq!(loaded.scripts[1].enabled, false);

    assert_eq!(loaded.scripts[2].name, "Shared");
    assert_eq!(loaded.scripts[2].script_type, 2);
    assert_eq!(loaded.scripts[2].parent_name, Some("Ball".to_string()));
    assert!(loaded.scripts[2].code.ends_with(' '));
}

#[test]
fn settings_gravity_and_camera_round_trip() {
    let state = sample_state();
    let mut bytes = state.to_bytes().expect("serialize map");
    bytes[21] = 1;
    let loaded = load_bytes(bytes).expect("load map with legacy contact shadows enabled");

    assert_eq!(loaded.version, FORMAT_VERSION);
    assert_eq!(loaded.settings.ssao, true);
    assert_eq!(loaded.settings.bloom, true);
    assert_eq!(loaded.settings.show_studs, false);
    assert_vec3_eq(loaded.gravity, state.gravity);
    assert_transform_eq(&loaded.camera_transform, &state.camera_transform);
    let saved = loaded.to_bytes().expect("reserialize map");
    assert_eq!(saved[20..24], [1, 0, 1, 0]);
}

#[test]
fn lighting_round_trip_preserves_every_cloud_property() {
    let state = sample_state();
    let loaded = round_trip(&state);
    assert_lighting_eq(&loaded.lighting, &state.lighting);
}

#[test]
fn lighting_round_trip_with_defaults_is_stable() {
    let mut state = sample_state();
    state.lighting = VrtxLighting::default();
    let loaded = round_trip(&state);
    assert_lighting_eq(&loaded.lighting, &VrtxLighting::default());
}

#[test]
fn players_round_trip_preserves_all_properties() {
    let state = sample_state();
    let loaded = round_trip(&state);
    assert_players_eq(&loaded.players, &state.players);
}

#[test]
fn players_round_trip_with_defaults_is_stable() {
    let mut state = sample_state();
    state.players = VrtxPlayers::default();
    let loaded = round_trip(&state);
    assert_players_eq(&loaded.players, &VrtxPlayers::default());
}

#[test]
fn images_round_trip_preserves_all_properties() {
    let mut state = sample_state();
    state.images[1].parent_brick_index = Some(0);
    let loaded = round_trip(&state);

    assert_eq!(loaded.images.len(), 2);

    assert_eq!(loaded.images[0].name, "Poster");
    assert_eq!(loaded.images[0].asset_id, 123);
    assert_eq!(loaded.images[0].face, None);
    assert_eq!(loaded.images[0].parent_name, None);
    assert_eq!(loaded.images[0].parent_brick_index, None);
    assert_transform_eq(&loaded.images[0].transform, &state.images[0].transform);

    assert_eq!(loaded.images[1].name, "Decal");
    assert_eq!(loaded.images[1].asset_id, 456);
    assert_eq!(loaded.images[1].face, Some("top".to_string()));
    assert_eq!(loaded.images[1].parent_name, Some("Baseplate".to_string()));
    assert_eq!(loaded.images[1].parent_brick_index, Some(0));
    assert_transform_eq(&loaded.images[1].transform, &state.images[1].transform);
}

#[test]
fn version_seven_files_load_without_images() {
    let mut state = sample_state();
    state.version = 7;
    let loaded = round_trip(&state);
    assert_eq!(loaded.version, 7);
    assert!(
        loaded.images.is_empty(),
        "pre-v8 files have no images section"
    );
    assert!(
        loaded.meshes.is_empty(),
        "pre-v9 files have no meshes section"
    );
}

#[test]
fn meshes_round_trip_preserves_all_properties() {
    let state = sample_state();
    let loaded = round_trip(&state);

    assert_eq!(loaded.meshes.len(), 2);

    assert_eq!(loaded.meshes[0].name, "Chair");
    assert_eq!(loaded.meshes[0].asset_id, 789);
    assert_eq!(loaded.meshes[0].normalize, false);
    assert_eq!(loaded.meshes[0].parent_name, None);
    assert_transform_eq(&loaded.meshes[0].transform, &state.meshes[0].transform);
    assert_eq!(loaded.meshes[0].physics_enabled, true);
    assert_f32_eq(loaded.meshes[0].bounciness, 0.2);
    assert_eq!(loaded.meshes[0].player_can_collide, true);
    assert_f32_eq(loaded.meshes[0].friction, 0.6);
    assert_f32_eq(loaded.meshes[0].gravity_scale, 1.5);
    assert_f32_eq(loaded.meshes[0].mass, 8.0);

    assert_eq!(loaded.meshes[1].name, "Rocks");
    assert_eq!(loaded.meshes[1].asset_id, 321);
    assert_eq!(loaded.meshes[1].normalize, true);
    assert_eq!(loaded.meshes[1].parent_name, Some("Baseplate".to_string()));
    assert_transform_eq(&loaded.meshes[1].transform, &state.meshes[1].transform);
    assert_eq!(loaded.meshes[1].physics_enabled, false);
    assert_f32_eq(loaded.meshes[1].bounciness, 0.0);
    assert_eq!(loaded.meshes[1].player_can_collide, false);
    assert_f32_eq(loaded.meshes[1].friction, 0.9);
    assert_f32_eq(loaded.meshes[1].gravity_scale, 0.0);
    assert_f32_eq(loaded.meshes[1].mass, 100.0);
}

#[test]
fn sounds_round_trip_preserves_all_properties() {
    let state = sample_state();
    let loaded = round_trip(&state);

    assert_eq!(loaded.sounds.len(), 1);
    assert_eq!(loaded.sounds[0].name, "Theme");
    assert_eq!(loaded.sounds[0].asset_id, 777);
    assert_f32_eq(loaded.sounds[0].volume, 80.0);
    assert_f32_eq(loaded.sounds[0].speed, 1.25);
    assert!(loaded.sounds[0].looped);
    assert!(loaded.sounds[0].replicate_time);
    assert!(loaded.sounds[0].playing);
    assert!(!loaded.sounds[0].spatial);
    assert_eq!(loaded.sounds[0].parent_name, None);
    assert_transform_eq(&loaded.sounds[0].transform, &state.sounds[0].transform);
}

#[test]
fn pre_v14_files_load_without_sounds() {
    let mut state = sample_state();
    state.version = 13;
    let loaded = round_trip(&state);
    assert_eq!(loaded.version, 13);
    assert!(
        loaded.sounds.is_empty(),
        "pre-v14 files have no sounds section"
    );
}

#[test]
fn textures_round_trip_preserves_all_properties() {
    let state = sample_state();
    let loaded = round_trip(&state);

    assert_eq!(loaded.textures.len(), 2);

    assert_eq!(loaded.textures[0].name, "Texture");
    assert_eq!(loaded.textures[0].id_string, "mesh/789");
    assert_eq!(loaded.textures[0].parent_name, Some("Chair".to_string()));

    assert_eq!(loaded.textures[1].name, "CustomSkin");
    assert_eq!(loaded.textures[1].id_string, "image/42");
    assert_eq!(loaded.textures[1].parent_name, Some("Chair".to_string()));
}

#[test]
fn bevel_settings_round_trip_and_default_for_older_maps() {
    let mut state = sample_state();
    state.settings.disable_all_bevels = true;
    state.bricks[0].disable_bevel = true;

    let loaded = round_trip(&state);
    assert!(loaded.settings.disable_all_bevels);
    assert!(loaded.bricks[0].disable_bevel);
    assert!(!loaded.bricks[1].disable_bevel);

    state.version = super::types::BEVEL_SETTINGS_VERSION - 1;
    let legacy = round_trip(&state);
    assert!(!legacy.settings.disable_all_bevels);
    assert!(legacy.bricks.iter().all(|brick| !brick.disable_bevel));
}

#[test]
fn empty_state_round_trip() {
    let state = VrtxFileState {
        version: FORMAT_VERSION,
        gravity: Vec3::ZERO,
        settings: VrtxSettings {
            ssao: false,
            bloom: false,
            show_studs: true,
            disable_all_bevels: false,
        },
        lighting: VrtxLighting::default(),
        players: VrtxPlayers::default(),
        camera_transform: Transform::IDENTITY,
        tools: Vec::new(),
        bricks: Vec::new(),
        scripts: Vec::new(),
        images: Vec::new(),
        meshes: Vec::new(),
        textures: Vec::new(),
        sounds: Vec::new(),
    };
    let loaded = round_trip(&state);
    assert_eq!(loaded.version, FORMAT_VERSION);
    assert!(loaded.bricks.is_empty());
    assert!(loaded.scripts.is_empty());
    assert!(loaded.images.is_empty());
    assert!(loaded.meshes.is_empty());
    assert_eq!(loaded.settings.bloom, false);
}

fn write_u8_to(v: &mut Vec<u8>, b: u8) {
    v.push(b);
}

fn write_u16_to(v: &mut Vec<u8>, n: u16) {
    v.extend_from_slice(&n.to_le_bytes());
}

fn write_u32_to(v: &mut Vec<u8>, n: u32) {
    v.extend_from_slice(&n.to_le_bytes());
}

fn write_f32_to(v: &mut Vec<u8>, f: f32) {
    v.extend_from_slice(&f.to_le_bytes());
}

fn write_str_u16_to(v: &mut Vec<u8>, s: &str) {
    write_u16_to(v, s.len() as u16);
    v.extend_from_slice(s.as_bytes());
}

fn write_str_u32_to(v: &mut Vec<u8>, s: &str) {
    write_u32_to(v, s.len() as u32);
    v.extend_from_slice(s.as_bytes());
}

fn write_vec3_to(v: &mut Vec<u8>, x: f32, y: f32, z: f32) {
    write_f32_to(v, x);
    write_f32_to(v, y);
    write_f32_to(v, z);
}

fn write_quat_to(v: &mut Vec<u8>, q: Quat) {
    write_f32_to(v, q.x);
    write_f32_to(v, q.y);
    write_f32_to(v, q.z);
    write_f32_to(v, q.w);
}

fn write_brick_to(v: &mut Vec<u8>, name: &str, version: u32) {
    write_str_u16_to(v, name);
    write_vec3_to(v, 1.0, 2.0, 3.0);
    write_quat_to(v, Quat::IDENTITY);
    write_vec3_to(v, 1.0, 1.0, 1.0);
    write_u8_to(v, 0);
    write_f32_to(v, 0.5);
    write_f32_to(v, 0.5);
    write_f32_to(v, 0.5);
    write_f32_to(v, 1.0);
    write_u8_to(v, 1);
    write_f32_to(v, 0.4);
    if version >= 2 {
        write_u8_to(v, 1);
    }
    if version >= 3 {
        write_f32_to(v, 0.6);
        write_f32_to(v, 1.5);
        write_f32_to(v, 7.0);
    }
    if version >= 6 {
        write_u8_to(v, 0);
    }
    if version >= 15 {
        write_u8_to(v, 1);
    }
}

fn load_bytes(bytes: Vec<u8>) -> std::io::Result<VrtxFileState> {
    let path = temp_path("bytes");
    std::fs::write(&path, &bytes).expect("write temp file");
    let result = VrtxFileState::load_from_file(&path);
    let _ = std::fs::remove_file(&path);
    result
}

#[test]
fn version_zero_file_loads_with_expected_defaults() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 0);
    write_vec3_to(&mut bytes, 0.0, -52.332, 0.0);
    write_u32_to(&mut bytes, 0);

    let state = load_bytes(bytes).expect("v0 should load");
    assert_eq!(state.version, 0);
    assert_vec3_eq(state.gravity, Vec3::new(0.0, -52.332, 0.0));
    assert_eq!(state.settings.ssao, false);
    assert_eq!(state.settings.bloom, true);
    assert_eq!(state.settings.show_studs, true);
    assert!(state.bricks.is_empty());
    assert_lighting_eq(&state.lighting, &VrtxLighting::default());
}

#[test]
fn version_three_file_applies_field_gates_and_defaults() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 3);
    write_vec3_to(&mut bytes, 0.0, -1.0, 0.0);
    write_u8_to(&mut bytes, 1);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 1);
    write_vec3_to(&mut bytes, 10.0, 5.0, 0.0);
    write_quat_to(&mut bytes, Quat::IDENTITY);
    write_u32_to(&mut bytes, 1);
    write_brick_to(&mut bytes, "LegacyBrick", 3);

    let state = load_bytes(bytes).expect("v3 should load");
    assert_eq!(state.bricks.len(), 1);
    let brick = &state.bricks[0];
    assert_eq!(brick.name, "LegacyBrick");
    assert_eq!(brick.show_studs, true, "show_studs defaults true before v6");
    assert_eq!(brick.player_can_collide, true);
    assert_f32_eq(brick.friction, 0.6);
    assert_f32_eq(brick.gravity_scale, 1.5);
    assert_f32_eq(brick.mass, 7.0);
    assert_lighting_eq(&state.lighting, &VrtxLighting::default());
}

#[test]
fn version_three_settings_default_show_studs_true() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 3);
    write_vec3_to(&mut bytes, 0.0, -1.0, 0.0);
    write_u8_to(&mut bytes, 1);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 1);
    write_vec3_to(&mut bytes, 10.0, 5.0, 0.0);
    write_quat_to(&mut bytes, Quat::IDENTITY);
    write_u32_to(&mut bytes, 0);

    let state = load_bytes(bytes).expect("v3 should load");
    assert_eq!(state.settings.show_studs, true, "show_studs defaults true before v16");
}

#[test]
fn version_five_script_enabled_byte_is_read() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 5);
    write_vec3_to(&mut bytes, 0.0, -1.0, 0.0);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 1);
    write_vec3_to(&mut bytes, 0.0, 0.0, 0.0);
    write_quat_to(&mut bytes, Quat::IDENTITY);
    write_u32_to(&mut bytes, 0);
    write_u32_to(&mut bytes, 1);
    write_str_u16_to(&mut bytes, "OldScript");
    write_u8_to(&mut bytes, 0);
    write_str_u32_to(&mut bytes, "print(1)");
    write_u16_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 0);

    let state = load_bytes(bytes).expect("v5 should load");
    assert_eq!(state.scripts.len(), 1);
    assert_eq!(state.scripts[0].name, "OldScript");
    assert_eq!(state.scripts[0].enabled, false);
}

#[test]
fn version_six_file_keeps_show_studs() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 6);
    write_vec3_to(&mut bytes, 0.0, -1.0, 0.0);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 1);
    write_vec3_to(&mut bytes, 0.0, 0.0, 0.0);
    write_quat_to(&mut bytes, Quat::IDENTITY);
    write_u32_to(&mut bytes, 1);
    write_brick_to(&mut bytes, "Studless", 6);
    write_u32_to(&mut bytes, 0);

    let state = load_bytes(bytes).expect("v6 should load");
    assert_eq!(state.bricks[0].show_studs, false);
    assert_eq!(
        state.bricks[0].material,
        crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
        "material defaults to SmoothPlastic before v15"
    );
    assert_lighting_eq(&state.lighting, &VrtxLighting::default());
}

#[test]
fn brick_material_names_cover_every_surface() {
    use crate::common::game::bricks::components::BrickMaterial;
    for material in [
        BrickMaterial::SmoothPlastic,
        BrickMaterial::Metal,
        BrickMaterial::Rock,
        BrickMaterial::Sand,
        BrickMaterial::Snow,
        BrickMaterial::WoodPlanks,
        BrickMaterial::Grass,
        BrickMaterial::Brick,
    ] {
        assert_eq!(BrickMaterial::from_u8(material.to_u8()), Some(material));
        assert_eq!(
            BrickMaterial::from_name(material.display_name()),
            Some(material)
        );
    }
    assert_eq!(BrickMaterial::from_u8(42), None);
    assert_eq!(
        BrickMaterial::from_name("Wood"),
        Some(BrickMaterial::WoodPlanks)
    );
    assert_eq!(BrickMaterial::from_name("Nope"), None);
}

#[test]
fn rejects_invalid_signature() {
    let err = load_bytes(vec![b'N', b'O', b'P', b'E', 0, 0, 0, 0]).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn rejects_unsupported_version() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 99);
    let err = load_bytes(bytes).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn rejects_truncated_v7_file() {
    let state = sample_state();
    let path = temp_path("truncated");
    state.save_to_file(&path).expect("save should succeed");
    let full = std::fs::read(&path).expect("read back");
    let _ = std::fs::remove_file(&path);

    let truncated = full[..full.len() - 8].to_vec();
    let err = load_bytes(truncated).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::UnexpectedEof);
}

#[test]
fn rejects_invalid_brick_shape_enum() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VRTX");
    write_u32_to(&mut bytes, 6);
    write_vec3_to(&mut bytes, 0.0, -1.0, 0.0);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 0);
    write_u8_to(&mut bytes, 1);
    write_vec3_to(&mut bytes, 0.0, 0.0, 0.0);
    write_quat_to(&mut bytes, Quat::IDENTITY);
    write_u32_to(&mut bytes, 1);
    write_str_u16_to(&mut bytes, "Bad");
    write_vec3_to(&mut bytes, 0.0, 0.0, 0.0);
    write_quat_to(&mut bytes, Quat::IDENTITY);
    write_vec3_to(&mut bytes, 1.0, 1.0, 1.0);
    write_u8_to(&mut bytes, 42);
    let err = load_bytes(bytes).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn godot_parser_handles_primitive_variants() {
    use super::godot::{GodotParser, GodotVariant};

    let mut bool_bytes = Vec::new();
    write_u32_to(&mut bool_bytes, 1);
    write_u32_to(&mut bool_bytes, 1);
    let mut p = GodotParser::new(&bool_bytes);
    assert!(matches!(
        p.parse_variant().unwrap(),
        GodotVariant::Bool(true)
    ));

    let mut int_bytes = Vec::new();
    write_u32_to(&mut int_bytes, 2);
    write_u32_to(&mut int_bytes, 42);
    let mut p = GodotParser::new(&int_bytes);
    assert!(matches!(p.parse_variant().unwrap(), GodotVariant::Int(42)));

    let mut float_bytes = Vec::new();
    write_u32_to(&mut float_bytes, 3);
    write_f32_to(&mut float_bytes, 3.5);
    let mut p = GodotParser::new(&float_bytes);
    assert!(matches!(p.parse_variant().unwrap(), GodotVariant::Float(f) if (f - 3.5).abs() < 1e-6));

    let mut str_bytes = Vec::new();
    write_u32_to(&mut str_bytes, 4);
    write_u32_to(&mut str_bytes, 2);
    str_bytes.extend_from_slice(b"ab");
    str_bytes.extend_from_slice(&[0, 0]);
    let mut p = GodotParser::new(&str_bytes);
    assert!(matches!(p.parse_variant().unwrap(), GodotVariant::String(s) if s == "ab"));

    let mut vec3_bytes = Vec::new();
    write_u32_to(&mut vec3_bytes, 9);
    write_f32_to(&mut vec3_bytes, 1.0);
    write_f32_to(&mut vec3_bytes, 2.0);
    write_f32_to(&mut vec3_bytes, 3.0);
    let mut p = GodotParser::new(&vec3_bytes);
    assert!(
        matches!(p.parse_variant().unwrap(), GodotVariant::Vector3(v) if v == Vec3::new(1.0, 2.0, 3.0))
    );

    let mut color_bytes = Vec::new();
    write_u32_to(&mut color_bytes, 20);
    write_f32_to(&mut color_bytes, 0.1);
    write_f32_to(&mut color_bytes, 0.2);
    write_f32_to(&mut color_bytes, 0.3);
    write_f32_to(&mut color_bytes, 1.0);
    let mut p = GodotParser::new(&color_bytes);
    assert!(matches!(p.parse_variant().unwrap(), GodotVariant::Color(_)));

    let mut bad_bytes = Vec::new();
    write_u32_to(&mut bad_bytes, 999);
    let mut p = GodotParser::new(&bad_bytes);
    assert!(p.parse_variant().is_err());
}

#[test]
fn godot_parser_handles_dictionary_and_array() {
    use super::godot::{GodotParser, GodotVariant};

    let mut arr_bytes = Vec::new();
    write_u32_to(&mut arr_bytes, 28);
    write_u32_to(&mut arr_bytes, 2);
    write_u32_to(&mut arr_bytes, 1);
    write_u32_to(&mut arr_bytes, 0);
    write_u32_to(&mut arr_bytes, 1);
    write_u32_to(&mut arr_bytes, 7);
    let mut p = GodotParser::new(&arr_bytes);
    let parsed = p.parse_variant().unwrap();
    assert!(matches!(&parsed, GodotVariant::Array(a) if a.len() == 2));

    let mut dict_bytes = Vec::new();
    write_u32_to(&mut dict_bytes, 27);
    write_u32_to(&mut dict_bytes, 1);
    write_u32_to(&mut dict_bytes, 4);
    write_u32_to(&mut dict_bytes, 1);
    dict_bytes.extend_from_slice(b"v");
    dict_bytes.extend_from_slice(&[0, 0, 0]);
    write_u32_to(&mut dict_bytes, 2);
    write_u32_to(&mut dict_bytes, 3);
    let mut p = GodotParser::new(&dict_bytes);
    let parsed = p.parse_variant().unwrap();
    assert!(
        matches!(&parsed, GodotVariant::Dictionary(d) if d.get("v") == Some(&GodotVariant::Int(3)))
    );
}

#[test]
fn gcpf_rejects_invalid_magic() {
    let err = super::godot::decompress_gcpf_file(&[0u8; 16]).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn gcpf_rejects_short_file() {
    let err = super::godot::decompress_gcpf_file(b"GCPF").unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn gcpf_rejects_zero_block_size() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"GCPF");
    write_u32_to(&mut bytes, 0);
    write_u32_to(&mut bytes, 0);
    write_u32_to(&mut bytes, 100);
    let err = super::godot::decompress_gcpf_file(&bytes).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn to_bytes_matches_saved_file_and_round_trips() {
    let state = sample_state();
    let bytes = state.to_bytes().expect("to_bytes should succeed");
    assert!(bytes.len() > 8);
    assert_eq!(&bytes[..4], b"VRTX");
    let path = temp_path("to_bytes");
    state.save_to_file(&path).expect("save should succeed");
    let file_bytes = std::fs::read(&path).expect("read saved file");
    let _ = std::fs::remove_file(&path);
    assert_eq!(bytes, file_bytes);
    let loaded = load_bytes(bytes).expect("to_bytes output should load");
    assert_eq!(loaded.bricks.len(), state.bricks.len());
    assert_eq!(loaded.scripts.len(), state.scripts.len());
    assert_eq!(loaded.version, FORMAT_VERSION);
}

#[test]
fn detectors_round_trip_with_geometry_and_older_files_default_to_empty() {
    let mut state = sample_state();
    let detector = VrtxDetector {
        name: "Handle".into(),
        settings: crate::common::game::detectors::ClickDetector::new(true),
    };
    state.bricks[0].detectors.push(detector.clone());
    state.meshes[0].detectors.push(detector);
    let current = load_bytes(state.to_bytes().unwrap()).unwrap();
    assert_eq!(current.bricks[0].detectors, state.bricks[0].detectors);
    assert_eq!(current.meshes[0].detectors, state.meshes[0].detectors);
    state.version = super::types::DETECTORS_VERSION - 1;
    let legacy = load_bytes(state.to_bytes().unwrap()).unwrap();
    assert!(legacy.bricks[0].detectors.is_empty());
    assert!(legacy.meshes[0].detectors.is_empty());
}

#[test]
fn godot_legacy_bricks_without_collide_studs_still_load() {
    use super::godot::{GodotVariant, collect_bricks_recursive};
    fn legacy_brick(name: &str) -> GodotVariant {
        GodotVariant::Array(vec![
            GodotVariant::String(name.to_string()),
            GodotVariant::Vector3(Vec3::new(4.0, 1.0, 2.0)),
            GodotVariant::Vector3(Vec3::ZERO),
            GodotVariant::Vector3(Vec3::new(4.0, 1.0, 2.0)),
            GodotVariant::Color(Color::WHITE),
            GodotVariant::Nil,
            GodotVariant::Bool(false),
            GodotVariant::Float(0.3),
            GodotVariant::Nil,
            GodotVariant::Array(vec![]),
            GodotVariant::String("Cube".to_string()),
        ])
    }
    let nodes = vec![legacy_brick("Part"), legacy_brick("Part2")];
    let mut bricks = Vec::new();
    collect_bricks_recursive(&nodes, Transform::IDENTITY, &mut bricks);
    assert_eq!(
        bricks.len(),
        2,
        "legacy godot bricks without collide/studs fields must still load"
    );
    for brick in &bricks {
        assert!(brick.player_can_collide);
        assert!(brick.show_studs);
        assert_eq!(
            brick.material,
            crate::common::game::bricks::components::BrickMaterial::SmoothPlastic
        );
        assert!(brick.transform.scale.is_finite());
        assert!(brick.transform.scale.min_element() >= 0.01);
    }
}

#[test]
fn godot_nested_bricks_respect_parent_scale() {
    use super::godot::{GodotVariant, collect_bricks_recursive};
    let child = GodotVariant::Array(vec![
        GodotVariant::String("Part".to_string()),
        GodotVariant::Vector3(Vec3::new(1.0, 0.0, 0.0)),
        GodotVariant::Vector3(Vec3::ZERO),
        GodotVariant::Vector3(Vec3::new(4.0, 1.0, 2.0)),
        GodotVariant::Color(Color::WHITE),
        GodotVariant::Nil,
        GodotVariant::Bool(false),
        GodotVariant::Float(0.3),
        GodotVariant::Nil,
        GodotVariant::Array(vec![]),
        GodotVariant::String("Cube".to_string()),
        GodotVariant::Nil,
        GodotVariant::Nil,
        GodotVariant::Bool(true),
        GodotVariant::Bool(true),
    ]);
    let parent = GodotVariant::Array(vec![
        GodotVariant::String("Model".to_string()),
        GodotVariant::Vector3(Vec3::ZERO),
        GodotVariant::Vector3(Vec3::ZERO),
        GodotVariant::Vector3(Vec3::splat(2.0)),
        GodotVariant::Color(Color::WHITE),
        GodotVariant::Array(vec![child]),
        GodotVariant::Bool(false),
        GodotVariant::Float(0.3),
        GodotVariant::Nil,
        GodotVariant::Nil,
        GodotVariant::Nil,
    ]);
    let mut bricks = Vec::new();
    collect_bricks_recursive(&[parent], Transform::IDENTITY, &mut bricks);
    assert_eq!(bricks.len(), 1);
    let expected_x = 2.0 * 1.0 * 0.28;
    assert!(
        (bricks[0].transform.translation.x - expected_x).abs() < 1e-4,
        "child offset must be scaled by parent: got {:?}, expected x={}",
        bricks[0].transform.translation,
        expected_x
    );
}
