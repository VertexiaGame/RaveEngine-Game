#[cfg(feature = "bench")]
pub mod bench;
pub mod assets;
pub mod browser;
pub mod performance;
pub mod render_diag;
pub mod vrtx;

use bevy::prelude::*;

pub fn render_plugin() -> bevy::render::RenderPlugin {
    let backends = bevy::render::settings::Backends::from_env().unwrap_or_else(|| {
        if cfg!(target_os = "windows") {
            bevy::render::settings::Backends::VULKAN
        } else {
            bevy::render::settings::Backends::all()
        }
    });

    let mut instance_flags = bevy::render::settings::InstanceFlags::from_build_config();
    if backends.contains(bevy::render::settings::Backends::DX12) {
        instance_flags.remove(bevy::render::settings::InstanceFlags::DEBUG);
    }

    bevy::render::RenderPlugin {
        render_creation: bevy::render::settings::RenderCreation::Automatic(Box::new(
            bevy::render::settings::WgpuSettings {
                backends: Some(backends),
                disabled_features: Some(
                    bevy::render::settings::WgpuFeatures::TEXTURE_BINDING_ARRAY,
                ),
                instance_flags: instance_flags.with_env(),
                ..default()
            },
        )),
        ..default()
    }
}

pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(performance::PerformancePlugin);
        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            if let Some(render_app) = app.get_sub_app_mut(bevy::render::RenderApp) {
                render_app.add_systems(
                    bevy::render::RenderStartup,
                    cap_gpu_preprocessing_on_dx12.after(bevy::render::init_gpu_resource::<
                        bevy::render::batching::gpu_preprocessing::GpuPreprocessingSupport,
                    >),
                );
            }
            if render_diag::enabled_by_env() {
                app.add_plugins(render_diag::RenderCpuDiagnosticsPlugin);
            }
            app.add_systems(Startup, log_render_adapter);
        }
        #[cfg(feature = "bench")]
        {
            app.init_resource::<bench::BenchStats>();
            app.add_systems(First, bench::bench_begin_frame)
                .add_systems(Last, bench::bench_finish_frame);
        }
    }
}

fn log_render_adapter(
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    device: Option<Res<bevy::render::renderer::RenderDevice>>,
) {
    let Some(adapter) = adapter else {
        return;
    };
    let Some(device) = device else {
        return;
    };
    let features = device.features();
    let limits = device.limits();
    let culling_support = features.contains(
        bevy::render::settings::WgpuFeatures::INDIRECT_FIRST_INSTANCE
            | bevy::render::settings::WgpuFeatures::IMMEDIATES,
    ) && limits.max_storage_textures_per_shader_stage >= 12
        && limits.max_storage_buffers_per_shader_stage >= 10
        && limits.max_compute_workgroup_storage_size != 0;
    let preprocessing = if limits.max_compute_workgroup_size_x == 0 {
        "none"
    } else if culling_support {
        "culling"
    } else {
        "preprocessing-only"
    };
    info!(
        "Render adapter {:?} ({:?}) backend {:?} | dx12 shader compiler {:?} | gpu preprocessing capability {:?} | IMMEDIATES {} INDIRECT_FIRST_INSTANCE {} TEXTURE_BINDING_ARRAY {} TIMESTAMP_QUERY_INSIDE_PASSES {} PIPELINE_STATISTICS_QUERY {} | storage textures/stage {} storage buffers/stage {} compute workgroup storage {}",
        adapter.name,
        adapter.device_type,
        adapter.backend,
        bevy::render::settings::WgpuSettings::default().dx12_shader_compiler,
        preprocessing,
        features.contains(bevy::render::settings::WgpuFeatures::IMMEDIATES),
        features.contains(bevy::render::settings::WgpuFeatures::INDIRECT_FIRST_INSTANCE),
        features.contains(bevy::render::settings::WgpuFeatures::TEXTURE_BINDING_ARRAY),
        features.contains(bevy::render::settings::WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES),
        features.contains(bevy::render::settings::WgpuFeatures::PIPELINE_STATISTICS_QUERY),
        limits.max_storage_textures_per_shader_stage,
        limits.max_storage_buffers_per_shader_stage,
        limits.max_compute_workgroup_storage_size,
    );
}

fn cap_gpu_preprocessing_on_dx12(
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut support: ResMut<bevy::render::batching::gpu_preprocessing::GpuPreprocessingSupport>,
) {
    use bevy::render::batching::gpu_preprocessing::GpuPreprocessingMode;

    let Some(adapter) = adapter else {
        return;
    };
    if adapter.backend.to_str() != "dx12"
        || support.max_supported_mode != GpuPreprocessingMode::Culling
        || performance::gpu_culling_forced_by_env()
    {
        return;
    }

    support.max_supported_mode = GpuPreprocessingMode::PreprocessingOnly;
    info!(
        "DX12: GPU culling disabled, using GPU preprocessing without indirect drawing \
         (set VERTIGO_FORCE_GPU_CULLING=1 to override)"
    );
}
