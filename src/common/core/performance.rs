use bevy::core_pipeline::tonemapping::DebandDither;
use bevy::prelude::*;
use bevy::window::{PresentMode, PrimaryWindow, WindowMode};
use bevy::winit::{UpdateMode, WinitSettings};
use std::time::Duration;

#[derive(Component)]
pub struct PreviousTransform(pub Transform);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MsaaQuality {
    Off,
    Sample2,
    Sample4,
    Sample8,
}

impl MsaaQuality {
    pub fn samples(self) -> u32 {
        match self {
            MsaaQuality::Off => 1,
            MsaaQuality::Sample2 => 2,
            MsaaQuality::Sample4 => 4,
            MsaaQuality::Sample8 => 8,
        }
    }

    pub fn to_msaa(self) -> Msaa {
        Msaa::from_samples(self.samples())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowQuality {
    Off,
    Low,
    Medium,
    High,
}

impl ShadowQuality {
    pub fn shadow_map_size(self) -> usize {
        match self {
            ShadowQuality::Off => 512,
            ShadowQuality::Low => 1024,
            ShadowQuality::Medium => 2048,
            ShadowQuality::High => 4096,
        }
    }

    pub fn cascade_count(self) -> usize {
        match self {
            ShadowQuality::Off => 1,
            ShadowQuality::Low => 2,
            ShadowQuality::Medium => 3,
            ShadowQuality::High => 4,
        }
    }

    pub fn shadow_bias(self) -> (f32, f32) {
        match self {
            ShadowQuality::Off | ShadowQuality::Low => (0.03, 1.0),
            ShadowQuality::Medium => (0.02, 0.6),
            ShadowQuality::High => (0.015, 0.4),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VsyncMode {
    Off,
    On,
    Adaptive,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowCascades {
    Two,
    Three,
    Four,
}

impl ShadowCascades {
    pub fn count(self) -> usize {
        match self {
            ShadowCascades::Two => 2,
            ShadowCascades::Three => 3,
            ShadowCascades::Four => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowFilter {
    Fast,
    HighQuality,
    Temporal,
}

impl ShadowFilter {
    pub fn method(self) -> bevy::light::ShadowFilteringMethod {
        match self {
            ShadowFilter::Fast => bevy::light::ShadowFilteringMethod::Hardware2x2,
            ShadowFilter::HighQuality => bevy::light::ShadowFilteringMethod::Gaussian,
            ShadowFilter::Temporal => bevy::light::ShadowFilteringMethod::Temporal,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloudQuality {
    Off,
    Low,
    Medium,
    High,
}

impl CloudQuality {
    pub fn preset(self) -> (bool, f32, u32, u32) {
        match self {
            CloudQuality::Off => (false, 0.5, 6, 3),
            CloudQuality::Low => (true, 0.5, 10, 4),
            CloudQuality::Medium => (true, 0.75, 16, 8),
            CloudQuality::High => (true, 1.0, 24, 8),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ViewDistance {
    Low,
    #[default]
    Medium,
    High,
}

impl ViewDistance {
    pub fn brick_lod_distances(self) -> (f32, f32) {
        match self {
            ViewDistance::Low => (48.0, 96.0),
            ViewDistance::Medium => (64.0, 128.0),
            ViewDistance::High => (80.0, 160.0),
        }
    }
}

#[derive(Resource)]
pub struct GraphicsSettings {
    pub ssao: bool,
    pub contact_shadows: bool,
    pub bloom: bool,
    pub taa: bool,
    pub msaa: MsaaQuality,
    pub shadow_quality: ShadowQuality,
    pub shadow_filter: ShadowFilter,
    pub vsync: VsyncMode,
    pub cloud_quality: CloudQuality,
    pub view_distance: ViewDistance,
}

impl GraphicsSettings {
    pub fn effective_msaa(&self) -> Msaa {
        if self.taa || self.ssao {
            Msaa::Off
        } else {
            self.msaa.to_msaa()
        }
    }

    pub fn effective_shadow_filter(&self) -> bevy::light::ShadowFilteringMethod {
        if self.taa {
            bevy::light::ShadowFilteringMethod::Temporal
        } else {
            self.shadow_filter.method()
        }
    }

    pub fn fxaa_enabled(&self) -> bool {
        !self.taa && self.effective_msaa() == Msaa::Off
    }

    pub fn sharpening_enabled(&self) -> bool {
        self.taa
    }

    pub fn ssao_quality(
        &self,
    ) -> bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel {
        match self.shadow_quality {
            ShadowQuality::High => {
                bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Ultra
            }
            ShadowQuality::Medium => {
                bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::High
            }
            _ => bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Medium,
        }
    }

    pub fn bloom_settings(&self) -> bevy::post_process::bloom::Bloom {
        use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
        if self.shadow_quality == ShadowQuality::High {
            Bloom {
                intensity: 0.28,
                low_frequency_boost: 0.75,
                low_frequency_boost_curvature: 0.95,
                high_pass_frequency: 1.0,
                prefilter: BloomPrefilter {
                    threshold: 0.55,
                    threshold_softness: 0.45,
                },
                composite_mode: BloomCompositeMode::Additive,
                max_mip_dimension: 512,
                scale: Vec2::ONE,
            }
        } else {
            Bloom {
                intensity: 0.18,
                low_frequency_boost: 0.6,
                low_frequency_boost_curvature: 0.9,
                high_pass_frequency: 1.0,
                prefilter: BloomPrefilter {
                    threshold: 0.8,
                    threshold_softness: 0.5,
                },
                composite_mode: BloomCompositeMode::Additive,
                max_mip_dimension: 512,
                scale: Vec2::ONE,
            }
        }
    }

    pub fn contact_shadow_settings(&self) -> bevy::pbr::ContactShadows {
        if self.shadow_quality == ShadowQuality::High {
            bevy::pbr::ContactShadows {
                linear_steps: 32,
                thickness: 0.06,
                length: 0.5,
            }
        } else {
            bevy::pbr::ContactShadows::default()
        }
    }

    pub fn cascade_config(&self) -> bevy::light::CascadeShadowConfig {
        use bevy::light::CascadeShadowConfigBuilder;
        match self.shadow_quality {
            ShadowQuality::High => CascadeShadowConfigBuilder {
                num_cascades: 4,
                minimum_distance: 0.1,
                maximum_distance: 300.0,
                first_cascade_far_bound: 10.0,
                overlap_proportion: 0.15,
            }
            .build(),
            ShadowQuality::Medium => CascadeShadowConfigBuilder {
                num_cascades: 3,
                minimum_distance: 0.1,
                maximum_distance: 200.0,
                first_cascade_far_bound: 12.0,
                overlap_proportion: 0.2,
            }
            .build(),
            ShadowQuality::Low => CascadeShadowConfigBuilder {
                num_cascades: 2,
                minimum_distance: 0.3,
                maximum_distance: 120.0,
                first_cascade_far_bound: 12.0,
                overlap_proportion: 0.25,
            }
            .build(),
            ShadowQuality::Off => CascadeShadowConfigBuilder {
                num_cascades: 1,
                minimum_distance: 0.3,
                maximum_distance: 60.0,
                first_cascade_far_bound: 60.0,
                overlap_proportion: 0.2,
            }
            .build(),
        }
    }
}

pub fn shadows_disabled_by_env() -> bool {
    for key in ["VERTIGO_NO_SHADOWS", "VERTIGO_DISABLE_SHADOWS"] {
        if let Ok(value) = std::env::var(key) {
            let normalized = value.trim().to_lowercase();
            if matches!(normalized.as_str(), "1" | "true" | "yes" | "on") {
                return true;
            }
        }
    }
    std::env::args().any(|arg| arg == "--no-shadows" || arg == "--disable-shadows")
}

pub fn msaa_disabled_by_env() -> bool {
    for key in ["VERTIGO_NO_MSAA", "VERTIGO_DISABLE_MSAA"] {
        if let Ok(value) = std::env::var(key) {
            let normalized = value.trim().to_lowercase();
            if matches!(normalized.as_str(), "1" | "true" | "yes" | "on") {
                return true;
            }
        }
    }
    std::env::args().any(|arg| arg == "--no-msaa" || arg == "--disable-msaa")
}

pub fn continuous_update_forced_by_env() -> bool {
    for key in ["VERTIGO_FORCE_CONTINUOUS", "VERTIGO_BENCH"] {
        if let Ok(value) = std::env::var(key) {
            let normalized = value.trim().to_lowercase();
            if matches!(normalized.as_str(), "1" | "true" | "yes" | "on") {
                return true;
            }
        }
    }
    false
}

pub fn gpu_culling_forced_by_env() -> bool {
    std::env::var("VERTIGO_FORCE_GPU_CULLING").is_ok_and(|value| {
        let normalized = value.trim().to_lowercase();
        matches!(normalized.as_str(), "1" | "true" | "yes" | "on")
    })
}

pub fn indirect_drawing_disabled_by_env() -> bool {
    std::env::var("VERTIGO_NO_INDIRECT").is_ok_and(|value| {
        let normalized = value.trim().to_lowercase();
        matches!(normalized.as_str(), "1" | "true" | "yes" | "on")
    })
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        let cloud_quality = if crate::client::sky::clouds::config::clouds_disabled_by_env() {
            CloudQuality::Off
        } else {
            CloudQuality::Medium
        };
        let shadow_quality = if shadows_disabled_by_env() {
            ShadowQuality::Off
        } else {
            ShadowQuality::Medium
        };
        let msaa = if msaa_disabled_by_env() {
            MsaaQuality::Off
        } else {
            MsaaQuality::Sample2
        };
        Self {
            ssao: false,
            contact_shadows: false,
            bloom: false,
            taa: false,
            msaa,
            shadow_quality,
            shadow_filter: ShadowFilter::HighQuality,
            vsync: VsyncMode::On,
            cloud_quality,
            view_distance: ViewDistance::Medium,
        }
    }
}

pub struct PerformancePlugin;

impl Plugin for PerformancePlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.register_required_components::<Camera3d, bevy::light::ShadowFilteringMethod>()
                .insert_resource(WinitSettings::desktop_app())
                .init_resource::<GraphicsSettings>()
                .add_systems(Update, manage_winit_performance)
                .add_systems(Last, apply_graphics_settings);
        }
    }
}

fn bloom_matches(
    a: &bevy::post_process::bloom::Bloom,
    b: &bevy::post_process::bloom::Bloom,
) -> bool {
    a.intensity == b.intensity
        && a.low_frequency_boost == b.low_frequency_boost
        && a.low_frequency_boost_curvature == b.low_frequency_boost_curvature
        && a.high_pass_frequency == b.high_pass_frequency
        && a.prefilter.threshold == b.prefilter.threshold
        && a.prefilter.threshold_softness == b.prefilter.threshold_softness
        && a.composite_mode == b.composite_mode
        && a.max_mip_dimension == b.max_mip_dimension
        && a.scale == b.scale
}

pub fn apply_graphics_settings(
    settings: Res<GraphicsSettings>,
    mut commands: Commands,
    main_cameras: Query<
        (
            Entity,
            &Camera,
            Option<&Msaa>,
            Option<&bevy::light::ShadowFilteringMethod>,
            Option<&bevy::post_process::bloom::Bloom>,
            Option<&bevy::pbr::ScreenSpaceAmbientOcclusion>,
            Option<&bevy::pbr::ContactShadows>,
            Option<&bevy::anti_alias::taa::TemporalAntiAliasing>,
            Option<&bevy::anti_alias::fxaa::Fxaa>,
            Option<&bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening>,
            Option<&bevy::camera::visibility::RenderLayers>,
            Has<bevy::camera::Hdr>,
            Option<&DebandDither>,
        ),
        With<Camera3d>,
    >,
    prepass_cameras: Query<
        (
            Entity,
            &Camera,
            Option<&bevy::core_pipeline::prepass::DepthPrepass>,
            Option<&bevy::core_pipeline::prepass::NormalPrepass>,
            Option<&bevy::core_pipeline::prepass::MotionVectorPrepass>,
            Option<&bevy::render::camera::TemporalJitter>,
            Option<&bevy::render::camera::MipBias>,
            Option<&bevy::camera::visibility::RenderLayers>,
            Option<&bevy::render::occlusion_culling::OcclusionCulling>,
        ),
        With<Camera3d>,
    >,
    other_cameras: Query<
        (Entity, Option<&Msaa>, Has<bevy::camera::Hdr>),
        (With<Camera2d>, Without<Camera3d>),
    >,
    mut directional_light_shadow_map: ResMut<bevy::light::DirectionalLightShadowMap>,
    mut directional_lights: Query<(
        Option<&mut bevy::light::CascadeShadowConfig>,
        &mut bevy::light::DirectionalLight,
    )>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    lighting_config: Option<ResMut<crate::client::sky::LightingConfig>>,
    mut prev_applied: Local<Option<(ShadowQuality, VsyncMode)>>,
) {
    let desired_size = settings.shadow_quality.shadow_map_size();
    if directional_light_shadow_map.size != desired_size {
        directional_light_shadow_map.size = desired_size;
    }

    let effective_msaa = settings.effective_msaa();
    let want_bloom = settings.bloom;
    let desired_bloom = settings.bloom_settings();
    let desired_ssao_quality = settings.ssao_quality();
    let desired_contact = settings.contact_shadow_settings();
    let desired_cascade = settings.cascade_config();
    let (desired_depth_bias, desired_normal_bias) = settings.shadow_quality.shadow_bias();

    for (
        entity,
        camera,
        msaa_opt,
        filter_opt,
        bloom_opt,
        ssao_opt,
        contact_opt,
        taa_opt,
        fxaa_opt,
        cas_opt,
        render_layers_opt,
        hdr,
        dither,
    ) in &main_cameras
    {
        // World and overlay cameras share a color target across editor and play modes.
        // Keep its format stable when a camera is replaced or bloom is toggled.
        if !hdr {
            commands.entity(entity).insert(bevy::camera::Hdr);
        }
        if !matches!(dither, Some(DebandDither::Disabled)) {
            commands.entity(entity).insert(DebandDither::Disabled);
        }
        let is_main = camera.order == 0 && render_layers_opt.is_none();
        if !is_main {
            if msaa_opt.map(|m| *m != effective_msaa).unwrap_or(true) {
                commands.entity(entity).insert(effective_msaa);
            }
            continue;
        }

        let full_target = camera.viewport.is_none();
        let want_taa = settings.taa && full_target;
        let want_ssao = settings.ssao && full_target;
        let want_contact = settings.contact_shadows && full_target;
        let want_fxaa = !want_taa && effective_msaa == Msaa::Off;
        let want_cas = want_taa && settings.sharpening_enabled();
        let effective_filter = if settings.taa && !want_taa {
            ShadowFilter::HighQuality.method()
        } else {
            settings.effective_shadow_filter()
        };
        if msaa_opt.map(|m| *m != effective_msaa).unwrap_or(true) {
            commands.entity(entity).insert(effective_msaa);
        }
        if filter_opt.map(|f| *f != effective_filter).unwrap_or(true) {
            commands.entity(entity).insert(effective_filter);
        }

        if want_bloom {
            let needs_insert = match bloom_opt {
                None => true,
                Some(current) => !bloom_matches(current, &desired_bloom),
            };
            if needs_insert {
                info!(
                    "Graphics: bloom enabled (intensity {:.2})",
                    desired_bloom.intensity
                );
                commands.entity(entity).insert(desired_bloom.clone());
            }
        } else if bloom_opt.is_some() {
            info!("Graphics: bloom disabled");
            commands.entity(entity).remove::<bevy::post_process::bloom::Bloom>();
        }

        if want_ssao {
            let needs_insert = match ssao_opt {
                None => true,
                Some(current) => current.quality_level != desired_ssao_quality,
            };
            if needs_insert {
                commands.entity(entity).insert(
                    bevy::pbr::ScreenSpaceAmbientOcclusion {
                        quality_level: desired_ssao_quality,
                        constant_object_thickness: 0.25,
                    },
                );
            }
        } else if ssao_opt.is_some() {
            commands
                .entity(entity)
                .remove::<bevy::pbr::ScreenSpaceAmbientOcclusion>();
        }

        if want_contact {
            let needs_insert = match contact_opt {
                None => true,
                Some(current) => {
                    current.linear_steps != desired_contact.linear_steps
                        || current.thickness != desired_contact.thickness
                        || current.length != desired_contact.length
                }
            };
            if needs_insert {
                commands.entity(entity).insert(desired_contact);
            }
        } else if contact_opt.is_some() {
            commands
                .entity(entity)
                .remove::<bevy::pbr::ContactShadows>();
        }

        if want_taa {
            if taa_opt.is_none() {
                info!("Graphics: TAA enabled, MSAA forced off");
                commands.entity(entity).insert((
                    bevy::anti_alias::taa::TemporalAntiAliasing::default(),
                    bevy::core_pipeline::prepass::MotionVectorPrepass,
                    bevy::core_pipeline::prepass::DepthPrepass,
                ));
            }
        } else if taa_opt.is_some() {
            info!("Graphics: TAA disabled");
            commands
                .entity(entity)
                .remove::<bevy::anti_alias::taa::TemporalAntiAliasing>();
        }

        if want_fxaa {
            if fxaa_opt.is_none() {
                commands
                    .entity(entity)
                    .insert(bevy::anti_alias::fxaa::Fxaa::default());
            }
        } else if fxaa_opt.is_some() {
            commands
                .entity(entity)
                .remove::<bevy::anti_alias::fxaa::Fxaa>();
        }

        if want_cas {
            let needs_insert = match cas_opt {
                None => true,
                Some(current) => {
                    current.enabled != true
                        || current.sharpening_strength != 0.45
                        || current.denoise != false
                }
            };
            if needs_insert {
                commands.entity(entity).insert(
                    bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening {
                        enabled: true,
                        sharpening_strength: 0.45,
                        denoise: false,
                    },
                );
            }
        } else if cas_opt.is_some() {
            commands.entity(entity).remove::<
                bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening,
            >();
        }
    }

    {
        for (
            entity,
            camera,
            depth_opt,
            normal_opt,
            motion_opt,
            jitter_opt,
            mip_opt,
            render_layers_opt,
            occlusion_opt,
        ) in &prepass_cameras
        {
            let is_main = camera.order == 0 && render_layers_opt.is_none();
            if !is_main {
                continue;
            }
            let full_target = camera.viewport.is_none();
            let want_taa = settings.taa && full_target;
            let need_motion = want_taa;
            let need_normal = settings.ssao && full_target;
            let need_depth = need_normal
                || (settings.contact_shadows && full_target)
                || want_taa
                || occlusion_opt.is_some();
            if need_depth && depth_opt.is_none() {
                commands
                    .entity(entity)
                    .insert(bevy::core_pipeline::prepass::DepthPrepass);
            } else if !need_depth && depth_opt.is_some() {
                commands
                    .entity(entity)
                    .remove::<bevy::core_pipeline::prepass::DepthPrepass>();
            }
            if need_normal && normal_opt.is_none() {
                commands
                    .entity(entity)
                    .insert(bevy::core_pipeline::prepass::NormalPrepass);
            } else if !need_normal && normal_opt.is_some() {
                commands
                    .entity(entity)
                    .remove::<bevy::core_pipeline::prepass::NormalPrepass>();
            }
            if need_motion && motion_opt.is_none() {
                commands.entity(entity).insert(
                    bevy::core_pipeline::prepass::MotionVectorPrepass,
                );
            } else if !need_motion
                && motion_opt.is_some()
                && !need_depth
                && !need_normal
            {
                commands.entity(entity).remove::<
                    bevy::core_pipeline::prepass::MotionVectorPrepass,
                >();
            }
            if !want_taa {
                if jitter_opt.is_some() {
                    commands
                        .entity(entity)
                        .remove::<bevy::render::camera::TemporalJitter>();
                }
                if mip_opt.is_some() {
                    commands
                        .entity(entity)
                        .remove::<bevy::render::camera::MipBias>();
                }
            }
        }
    }

    for (entity, msaa_opt, hdr) in &other_cameras {
        if msaa_opt.map(|m| *m != effective_msaa).unwrap_or(true) {
            commands.entity(entity).insert(effective_msaa);
        }
        if !hdr {
            commands.entity(entity).insert(bevy::camera::Hdr);
        }
    }

    for (cascade_opt, mut light) in &mut directional_lights {
        if let Some(mut cascade) = cascade_opt {
            if cascade.bounds != desired_cascade.bounds
                || cascade.overlap_proportion != desired_cascade.overlap_proportion
                || cascade.minimum_distance != desired_cascade.minimum_distance
            {
                *cascade = desired_cascade.clone();
            }
            if (light.shadow_depth_bias - desired_depth_bias).abs() > f32::EPSILON {
                light.shadow_depth_bias = desired_depth_bias;
            }
            if (light.shadow_normal_bias - desired_normal_bias).abs() > f32::EPSILON {
                light.shadow_normal_bias = desired_normal_bias;
            }
            if light.contact_shadows_enabled != settings.contact_shadows {
                light.contact_shadows_enabled = settings.contact_shadows;
            }
        }
    }

    let prev = *prev_applied;
    let current = (settings.shadow_quality, settings.vsync);
    if prev != Some(current) {
        *prev_applied = Some(current);
        let present_mode = match settings.vsync {
            VsyncMode::Off => PresentMode::Immediate,
            VsyncMode::On => PresentMode::Fifo,
            VsyncMode::Adaptive => PresentMode::AutoVsync,
        };
        for mut window in &mut windows {
            if window.present_mode != present_mode {
                window.present_mode = present_mode;
            }
        }

        if settings.shadow_quality == ShadowQuality::Off {
            for (_, mut light) in &mut directional_lights {
                light.shadow_maps_enabled = false;
            }
        } else if prev.map(|(quality, _)| quality) != Some(settings.shadow_quality) {
            if let Some(mut lighting) = lighting_config {
                lighting.set_changed();
            }
        }
    }
}

pub fn manage_winit_performance(
    mut winit_settings: ResMut<WinitSettings>,
    drag_state: Option<Res<crate::studio::tools::DragState>>,
    part_drag_state: Option<Res<crate::studio::tools::PartDragState>>,
    physics_state: Option<Res<crate::common::game::physics::PhysicsSimulationState>>,
    camera_query: Query<(Entity, &Transform), With<Camera3d>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut prev_transforms: Query<&mut PreviousTransform>,
    mut commands: Commands,
    mut last_mouse_position: Local<Option<Vec2>>,
    mut last_mouse_movement_time: Local<f32>,
    mouse_buttons: Option<Res<ButtonInput<MouseButton>>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
) {
    if continuous_update_forced_by_env() {
        winit_settings.focused_mode = UpdateMode::Continuous;
        winit_settings.unfocused_mode = UpdateMode::Continuous;
        return;
    }

    let current_time = time.elapsed_secs();

    let mut is_hovered = false;
    let mut is_fullscreen = false;

    if let Ok(window) = windows.single() {
        if !matches!(window.mode, WindowMode::Windowed) {
            is_fullscreen = true;
        }
        if let Some(cursor_pos) = window.cursor_position() {
            is_hovered = true;
            if let Some(last_pos) = *last_mouse_position {
                if cursor_pos.distance_squared(last_pos) > 0.0001 {
                    *last_mouse_position = Some(cursor_pos);
                    *last_mouse_movement_time = current_time;
                }
            } else {
                *last_mouse_position = Some(cursor_pos);
                *last_mouse_movement_time = current_time;
            }
        } else {
            *last_mouse_position = None;
        }
    }

    let time_since_last_move = current_time - *last_mouse_movement_time;
    let is_mouse_active = is_hovered && (time_since_last_move < 3.0);

    let buttons_pressed = mouse_buttons.is_some_and(|b| {
        b.any_pressed([
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Back,
            MouseButton::Forward,
        ])
    });
    let keys_pressed = keys.is_some_and(|k| {
        k.any_pressed([
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
            KeyCode::KeyQ,
            KeyCode::KeyE,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::Space,
            KeyCode::ShiftLeft,
            KeyCode::ShiftRight,
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
        ])
    });

    let mut is_active = is_fullscreen || is_mouse_active || buttons_pressed || keys_pressed;

    if let Some(ds) = drag_state {
        if ds.active {
            is_active = true;
        }
    }
    if let Some(pds) = part_drag_state {
        if pds.active {
            is_active = true;
        }
    }

    let mut physics_running = false;
    if let Some(ps) = physics_state {
        if *ps == crate::common::game::physics::PhysicsSimulationState::Running {
            physics_running = true;
            is_active = true;
        }
    }

    for (entity, transform) in &camera_query {
        if let Ok(mut prev) = prev_transforms.get_mut(entity) {
            let dist_sq = transform.translation.distance_squared(prev.0.translation);
            let rot_diff = transform.rotation.dot(prev.0.rotation).abs();
            if dist_sq > 0.00001 || rot_diff < 0.99999 {
                is_active = true;
            }
            prev.0 = *transform;
        } else {
            commands
                .entity(entity)
                .insert(PreviousTransform(*transform));
            is_active = true;
        }
    }

    if is_active {
        winit_settings.focused_mode = UpdateMode::Continuous;
    } else {
        winit_settings.focused_mode = UpdateMode::reactive(Duration::from_secs(60));
    }

    if physics_running {
        winit_settings.unfocused_mode = UpdateMode::Continuous;
    } else {
        winit_settings.unfocused_mode = UpdateMode::reactive_low_power(Duration::from_secs(60));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_with(shadow: ShadowQuality, taa: bool, msaa: MsaaQuality) -> GraphicsSettings {
        GraphicsSettings {
            ssao: false,
            contact_shadows: false,
            bloom: false,
            taa,
            msaa,
            shadow_quality: shadow,
            shadow_filter: ShadowFilter::HighQuality,
            vsync: VsyncMode::On,
            cloud_quality: CloudQuality::Medium,
            view_distance: ViewDistance::Medium,
        }
    }

    #[test]
    fn high_shadow_tier_uses_4k_maps_and_four_cascades() {
        assert_eq!(ShadowQuality::High.shadow_map_size(), 4096);
        assert_eq!(ShadowQuality::High.cascade_count(), 4);
        assert_eq!(ShadowQuality::Medium.shadow_map_size(), 2048);
        assert_eq!(ShadowQuality::Low.shadow_map_size(), 1024);
        let cfg = settings_with(ShadowQuality::High, true, MsaaQuality::Off).cascade_config();
        assert_eq!(cfg.bounds.len(), 4);
        let medium = settings_with(ShadowQuality::Medium, false, MsaaQuality::Sample2)
            .cascade_config();
        assert_eq!(medium.bounds.len(), 3);
    }

    #[test]
    fn taa_forces_msaa_off_and_temporal_filtering() {
        let taa_on = settings_with(ShadowQuality::High, true, MsaaQuality::Sample4);
        assert_eq!(taa_on.effective_msaa(), Msaa::Off);
        assert_eq!(
            taa_on.effective_shadow_filter(),
            bevy::light::ShadowFilteringMethod::Temporal
        );
        let taa_off = settings_with(ShadowQuality::Medium, false, MsaaQuality::Sample2);
        assert_eq!(taa_off.effective_msaa(), MsaaQuality::Sample2.to_msaa());
        assert_eq!(
            taa_off.effective_shadow_filter(),
            bevy::light::ShadowFilteringMethod::Gaussian
        );
    }

    #[test]
    fn high_tier_gets_stronger_bloom_and_ultra_ssao() {
        let high = settings_with(ShadowQuality::High, true, MsaaQuality::Off);
        let medium = settings_with(ShadowQuality::Medium, false, MsaaQuality::Sample2);
        assert!(high.bloom_settings().intensity > medium.bloom_settings().intensity);
        assert_eq!(
            high.ssao_quality(),
            bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Ultra
        );
        assert_eq!(
            medium.ssao_quality(),
            bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::High
        );
        assert!(high.contact_shadow_settings().linear_steps >= 32);
    }

    #[test]
    fn fxaa_only_when_no_msaa_and_no_taa() {
        assert!(settings_with(ShadowQuality::Off, false, MsaaQuality::Off).fxaa_enabled());
        assert!(!settings_with(ShadowQuality::Medium, false, MsaaQuality::Sample2).fxaa_enabled());
        assert!(!settings_with(ShadowQuality::High, true, MsaaQuality::Off).fxaa_enabled());
        assert!(settings_with(ShadowQuality::High, true, MsaaQuality::Off).sharpening_enabled());
    }

    #[test]
    fn high_bias_reduces_peter_panning_vs_low() {
        let (_, high_normal) = ShadowQuality::High.shadow_bias();
        let (_, low_normal) = ShadowQuality::Low.shadow_bias();
        assert!(high_normal < low_normal);
    }

    #[test]
    fn post_stack_syncs_bloom_ssao_taa_to_cameras() {
        let mut app = App::new();
        app.insert_resource(settings_with(ShadowQuality::Off, false, MsaaQuality::Off));
        app.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
        let cam = app
            .world_mut()
            .spawn((Camera3d::default(), Camera { order: 0, ..default() }))
            .id();
        let gizmo = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera {
                    order: 1,
                    ..default()
                },
                bevy::camera::visibility::RenderLayers::layer(1),
                Msaa::Sample2,
            ))
            .id();
        let ui = app.world_mut().spawn(Camera2d).id();
        for camera in [cam, gizmo] {
            app.world_mut().entity_mut(camera).insert(DebandDither::Enabled);
        }
        app.add_systems(Last, apply_graphics_settings);
        app.update();
        for camera in [cam, gizmo] {
            assert!(matches!(
                app.world().get::<DebandDither>(camera),
                Some(DebandDither::Disabled)
            ));
        }
        assert!(app.world().get::<bevy::post_process::bloom::Bloom>(cam).is_none());
        for camera in [cam, gizmo, ui] {
            assert!(app.world().get::<bevy::camera::Hdr>(camera).is_some());
        }
        {
            let mut settings = app.world_mut().resource_mut::<GraphicsSettings>();
            settings.shadow_quality = ShadowQuality::High;
            settings.taa = true;
            settings.bloom = true;
            settings.ssao = true;
            settings.contact_shadows = true;
        }
        app.update();
        assert!(app.world().get::<bevy::post_process::bloom::Bloom>(cam).is_some());
        assert!(
            app.world().get::<bevy::camera::Hdr>(cam).is_some(),
            "Bloom must be bundled with Hdr"
        );
        assert!(app
            .world()
            .get::<bevy::pbr::ScreenSpaceAmbientOcclusion>(cam)
            .is_some());
        assert!(app.world().get::<bevy::pbr::ContactShadows>(cam).is_some());
        assert!(app
            .world()
            .get::<bevy::anti_alias::taa::TemporalAntiAliasing>(cam)
            .is_some());
        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::MotionVectorPrepass>(cam)
                .is_some(),
            "TAA must be bundled with motion vectors"
        );
        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::DepthPrepass>(cam)
                .is_some(),
            "TAA must be bundled with a depth prepass"
        );
        assert_eq!(
            app.world().get::<Msaa>(cam),
            Some(&Msaa::Off),
            "TAA must force MSAA off"
        );
        assert_eq!(
            app.world().get::<Msaa>(gizmo),
            Some(&Msaa::Off),
            "shared-target cameras must mirror effective MSAA"
        );
        assert!(
            app.world().get::<bevy::camera::Hdr>(gizmo).is_some(),
            "shared-target cameras must mirror HDR"
        );
        assert!(
            app.world()
                .get::<bevy::post_process::bloom::Bloom>(gizmo)
                .is_none(),
            "post effects stay on the main camera only"
        );
        assert!(
            app.world()
                .get::<bevy::anti_alias::taa::TemporalAntiAliasing>(gizmo)
                .is_none(),
            "post effects stay on the main camera only"
        );

        app.world_mut().resource_mut::<GraphicsSettings>().bloom = false;
        app.update();
        assert!(app.world().get::<bevy::post_process::bloom::Bloom>(cam).is_none());
        for camera in [cam, gizmo, ui] {
            assert!(app.world().get::<bevy::camera::Hdr>(camera).is_some());
        }
    }

    #[test]
    fn inset_camera_uses_viewport_compatible_effects() {
        use bevy::anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing};
        use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;

        let mut app = App::new();
        let mut settings = settings_with(ShadowQuality::High, true, MsaaQuality::Off);
        settings.ssao = true;
        settings.contact_shadows = true;
        settings.bloom = true;
        app.insert_resource(settings)
            .insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 })
            .add_systems(Last, apply_graphics_settings);
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        app.update();
        assert!(app.world().get::<TemporalAntiAliasing>(camera).is_some());
        assert!(app.world().get::<bevy::pbr::ScreenSpaceAmbientOcclusion>(camera).is_some());
        assert!(app.world().get::<bevy::pbr::ContactShadows>(camera).is_some());

        app.world_mut().get_mut::<Camera>(camera).unwrap().viewport = Some(bevy::camera::Viewport {
            physical_position: UVec2::new(160, 100),
            physical_size: UVec2::new(960, 540),
            ..default()
        });
        app.update();
        let world = app.world();
        assert!(world.get::<Fxaa>(camera).is_some());
        assert!(world.get::<TemporalAntiAliasing>(camera).is_none());
        assert!(world.get::<ContrastAdaptiveSharpening>(camera).is_none());
        assert!(world.get::<bevy::pbr::ScreenSpaceAmbientOcclusion>(camera).is_none());
        assert!(world.get::<bevy::pbr::ContactShadows>(camera).is_none());
        assert!(world.get::<bevy::post_process::bloom::Bloom>(camera).is_some());
        assert_eq!(world.get::<bevy::light::ShadowFilteringMethod>(camera),
            Some(&bevy::light::ShadowFilteringMethod::Gaussian));
    }

    #[test]
    fn occlusion_culling_keeps_depth_prepass_with_msaa() {
        let mut app = App::new();
        app.insert_resource(settings_with(
            ShadowQuality::Off,
            false,
            MsaaQuality::Sample2,
        ));
        app.insert_resource(bevy::light::DirectionalLightShadowMap { size: 512 });
        let cam = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera {
                    order: 0,
                    ..default()
                },
                bevy::core_pipeline::prepass::DepthPrepass,
                bevy::render::occlusion_culling::OcclusionCulling,
            ))
            .id();
        app.add_systems(Last, apply_graphics_settings);
        app.update();
        app.update();
        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::DepthPrepass>(cam)
                .is_some(),
            "DepthPrepass must be kept while OcclusionCulling is enabled"
        );
        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::NormalPrepass>(cam)
                .is_none(),
            "Occlusion culling should skip the normal prepass when SSAO is off"
        );
    }

    #[test]
    fn taa_off_keeps_motion_vectors_while_other_prepasses_remain() {
        let mut app = App::new();
        app.insert_resource(settings_with(ShadowQuality::Medium, true, MsaaQuality::Off));
        app.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
        let occluded = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera {
                    order: 0,
                    ..default()
                },
                bevy::core_pipeline::prepass::DepthPrepass,
                bevy::core_pipeline::prepass::NormalPrepass,
                bevy::render::occlusion_culling::OcclusionCulling,
            ))
            .id();
        let plain = app
            .world_mut()
            .spawn((Camera3d::default(), Camera { order: 0, ..default() }))
            .id();
        app.add_systems(Last, apply_graphics_settings);
        app.update();
        app.update();
        for cam in [occluded, plain] {
            assert!(
                app.world()
                    .get::<bevy::anti_alias::taa::TemporalAntiAliasing>(cam)
                    .is_some(),
                "TAA should be applied"
            );
            assert!(
                app.world()
                    .get::<bevy::core_pipeline::prepass::MotionVectorPrepass>(cam)
                    .is_some(),
                "motion vectors should be applied with TAA"
            );
        }

        {
            let mut settings = app.world_mut().resource_mut::<GraphicsSettings>();
            settings.taa = false;
        }
        app.update();
        app.update();

        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::MotionVectorPrepass>(occluded)
                .is_some(),
            "motion vectors must be kept while other prepasses remain"
        );
        assert!(
            app.world()
                .get::<bevy::anti_alias::taa::TemporalAntiAliasing>(occluded)
                .is_none(),
            "TAA itself must be removed"
        );
        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::MotionVectorPrepass>(plain)
                .is_none(),
            "full teardown must remove motion vectors with the rest"
        );
        assert!(
            app.world()
                .get::<bevy::core_pipeline::prepass::DepthPrepass>(plain)
                .is_none(),
            "full teardown must remove depth with the rest"
        );
    }
}
