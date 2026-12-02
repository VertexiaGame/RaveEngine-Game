use bevy::{
    asset::load_embedded_asset,
    core_pipeline::core_3d::main_opaque_pass_3d,
    ecs::system::ResMut,
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderSystems,
        diagnostic::RecordDiagnostics,
        extract_resource::ExtractResourcePlugin,
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor,
            BindGroupLayoutEntries, CachedComputePipelineId, CachedPipelineState,
            ComputePassDescriptor, ComputePipelineDescriptor, Extent3d, Origin3d, PipelineCache,
            ShaderStages, TexelCopyTextureInfo, TextureAspect, binding_types::uniform_buffer,
        },
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue},
        texture::GpuImage,
    },
};
use std::borrow::Cow;

use super::{
    config::CloudsConfig,
    images::IMAGE_SIZE,
    uniforms::{CloudsImage, CloudsUniform, CloudsUniformBuffer},
};

const WORKGROUP_SIZE: u32 = 8;

pub(crate) const INIT_CHUNK_ROWS: u32 = 144;

pub(crate) fn init_chunk_range(next_row: u32) -> Option<(u32, u32)> {
    if next_row >= IMAGE_SIZE {
        return None;
    }
    Some((next_row, (IMAGE_SIZE - next_row).min(INIT_CHUNK_ROWS)))
}

#[derive(Resource, Clone, Copy)]
pub(crate) struct CameraMatrices {
    pub translation: Vec3,
    pub inverse_camera_view: Mat4,
    pub inverse_camera_projection: Mat4,
}

#[derive(Resource)]
struct CloudsUniformBindGroup(BindGroup);

#[derive(Resource)]
struct CloudsImageBindGroup(BindGroup);

fn prepare_uniforms_bind_group(
    mut commands: Commands,
    pipeline: Res<CloudsPipelineResource>,
    pipeline_cache: Res<PipelineCache>,
    render_queue: Res<RenderQueue>,
    mut clouds_uniform_buffer: ResMut<CloudsUniformBuffer>,
    camera: ResMut<CameraMatrices>,
    clouds_config: Res<CloudsConfig>,
    render_device: Res<RenderDevice>,
    time: Res<Time>,
    mut previous_inverse_camera_view: Local<Mat4>,
    mut cached_bind_group: Local<Option<BindGroup>>,
) {
    let buffer = clouds_uniform_buffer.buffer.get_mut();

    buffer.clouds_enabled = clouds_config.enabled as u32;
    buffer.previous_inverse_camera_view = *previous_inverse_camera_view;
    buffer.clouds_raymarch_steps_count = clouds_config.clouds_raymarch_steps_count;
    buffer.planet_radius = clouds_config.planet_radius;
    buffer.clouds_bottom_height = clouds_config.clouds_bottom_height;
    buffer.clouds_top_height = clouds_config.clouds_top_height;
    buffer.clouds_coverage = clouds_config.clouds_coverage;
    buffer.clouds_detail_strength = clouds_config.clouds_detail_strength;
    buffer.clouds_base_edge_softness = clouds_config.clouds_base_edge_softness;
    buffer.clouds_bottom_softness = clouds_config.clouds_bottom_softness;
    buffer.clouds_density = clouds_config.clouds_density;
    buffer.clouds_shadow_raymarch_steps_count = clouds_config.clouds_shadow_raymarch_steps_count;
    buffer.clouds_shadow_raymarch_step_size = clouds_config.clouds_shadow_raymarch_step_size;
    buffer.clouds_shadow_raymarch_step_multiply =
        clouds_config.clouds_shadow_raymarch_step_multiply;
    buffer.forward_scattering_g = clouds_config.forward_scattering_g;
    buffer.backward_scattering_g = clouds_config.backward_scattering_g;
    buffer.scattering_lerp = clouds_config.scattering_lerp;
    buffer.clouds_ambient_color_top = clouds_config.clouds_ambient_color_top;
    buffer.clouds_ambient_color_bottom = clouds_config.clouds_ambient_color_bottom;
    buffer.clouds_min_transmittance = clouds_config.clouds_min_transmittance;
    buffer.clouds_base_scale = clouds_config.clouds_base_scale;
    buffer.clouds_detail_scale = clouds_config.clouds_detail_scale;
    buffer.sun_dir = clouds_config.sun_dir;
    buffer.sun_color = clouds_config.sun_color;
    buffer.camera_translation = camera.translation;
    buffer.time = time.elapsed_secs_wrapped();
    buffer.reprojection_strength = clouds_config
        .reprojection_strength
        .powf(time.delta_secs() * 60.0);
    buffer.render_resolution = clouds_config.render_resolution;
    buffer.inverse_camera_view = camera.inverse_camera_view;
    *previous_inverse_camera_view = camera.inverse_camera_view;
    buffer.inverse_camera_projection = camera.inverse_camera_projection;
    buffer.wind_displacement += time.delta_secs() * clouds_config.wind_velocity;
    buffer.atlas_seed = 0.0;

    clouds_uniform_buffer
        .buffer
        .write_buffer(&render_device, &render_queue);

    let bind_group_uniforms = match cached_bind_group.as_ref() {
        Some(bind_group) => bind_group.clone(),
        None => {
            let bind_group = render_device.create_bind_group(
                None,
                &pipeline_cache.get_bind_group_layout(&pipeline.uniform_bind_group_layout),
                &BindGroupEntries::single(clouds_uniform_buffer.buffer.binding().unwrap().clone()),
            );
            *cached_bind_group = Some(bind_group.clone());
            bind_group
        }
    };
    commands.insert_resource(CloudsUniformBindGroup(bind_group_uniforms));
}

fn prepare_textures_bind_group(
    mut commands: Commands,
    pipeline: Res<CloudsPipelineResource>,
    pipeline_cache: Res<PipelineCache>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    clouds_image: Res<CloudsImage>,
    render_device: Res<RenderDevice>,
    mut clouds_state: ResMut<CloudsState>,
    mut last_atlas_image: Local<Option<Handle<Image>>>,
    mut cached_bind_group: Local<
        Option<(
            BindGroup,
            (
                Handle<Image>,
                Handle<Image>,
                Handle<Image>,
                Handle<Image>,
                Handle<Image>,
            ),
        )>,
    >,
) {
    if last_atlas_image.as_ref() != Some(&clouds_image.cloud_atlas_image) {
        *clouds_state = CloudsState::Loading;
        *last_atlas_image = Some(clouds_image.cloud_atlas_image.clone());
    }

    let current_textures = (
        clouds_image.cloud_render_image.clone(),
        clouds_image.cloud_render_previous_image.clone(),
        clouds_image.cloud_atlas_image.clone(),
        clouds_image.cloud_worley_image.clone(),
        clouds_image.sky_image.clone(),
    );
    if cached_bind_group
        .as_ref()
        .is_some_and(|(_, handles)| *handles == current_textures)
    {
        return;
    }

    let Some(cloud_render_view) = gpu_images.get(&clouds_image.cloud_render_image) else {
        return;
    };
    let Some(cloud_render_previous_view) =
        gpu_images.get(&clouds_image.cloud_render_previous_image)
    else {
        return;
    };
    let Some(cloud_atlas_view) = gpu_images.get(&clouds_image.cloud_atlas_image) else {
        return;
    };
    let Some(cloud_worley_view) = gpu_images.get(&clouds_image.cloud_worley_image) else {
        return;
    };
    let Some(sky_view) = gpu_images.get(&clouds_image.sky_image) else {
        return;
    };

    let bind_group = render_device.create_bind_group(
        None,
        &pipeline_cache.get_bind_group_layout(&pipeline.texture_bind_group_layout),
        &BindGroupEntries::sequential((
            &cloud_render_view.texture_view,
            &cloud_render_previous_view.texture_view,
            &cloud_atlas_view.texture_view,
            &cloud_worley_view.texture_view,
            &sky_view.texture_view,
        )),
    );
    *cached_bind_group = Some((bind_group.clone(), current_textures));
    commands.insert_resource(CloudsImageBindGroup(bind_group));
}

#[derive(Resource)]
pub(crate) struct CloudsPipelineResource {
    pub texture_bind_group_layout: BindGroupLayoutDescriptor,
    pub uniform_bind_group_layout: BindGroupLayoutDescriptor,
    pub init_pipeline: CachedComputePipelineId,
    pub update_pipeline: CachedComputePipelineId,
}

impl FromWorld for CloudsPipelineResource {
    fn from_world(world: &mut World) -> Self {
        let render_device = world.resource::<RenderDevice>();
        let texture_bind_group_layout = CloudsImage::bind_group_layout_descriptor(render_device);
        let shader = load_embedded_asset!(world, "shaders/clouds_compute.wgsl");
        let pipeline_cache = world.resource::<PipelineCache>();

        let entries = BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (uniform_buffer::<CloudsUniform>(false),),
        );

        let uniform_bind_group_layout =
            BindGroupLayoutDescriptor::new("uniform_bind_group_layout", &entries);

        let init_pipeline = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            zero_initialize_workgroup_memory: false,
            label: None,
            layout: vec![
                uniform_bind_group_layout.clone(),
                texture_bind_group_layout.clone(),
            ],
            immediate_size: 0,
            shader: shader.clone(),
            shader_defs: vec![],
            entry_point: Some(Cow::from("init")),
        });
        let update_pipeline = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            zero_initialize_workgroup_memory: false,
            label: None,
            layout: vec![
                uniform_bind_group_layout.clone(),
                texture_bind_group_layout.clone(),
            ],
            immediate_size: 0,
            shader,
            shader_defs: vec![],
            entry_point: Some(Cow::from("update")),
        });

        CloudsPipelineResource {
            texture_bind_group_layout,
            uniform_bind_group_layout,
            init_pipeline,
            update_pipeline,
        }
    }
}

#[derive(Resource, Default, PartialEq)]
enum CloudsState {
    #[default]
    Loading,
    Init {
        next_row: u32,
    },
    Update {
        noise_ready: bool,
    },
}

fn run_clouds_compute_pass(
    mut state: ResMut<CloudsState>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<CloudsPipelineResource>,
    texture_bind_group: Option<Res<CloudsImageBindGroup>>,
    uniform_bind_group: Option<Res<CloudsUniformBindGroup>>,
    clouds_config: Option<Res<CloudsConfig>>,
    clouds_image: Option<Res<CloudsImage>>,
    gpu_images: Option<Res<RenderAssets<GpuImage>>>,
    mut clouds_uniform_buffer: ResMut<CloudsUniformBuffer>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    mut render_context: RenderContext,
) {
    let Some(texture_bind_group) = texture_bind_group else {
        return;
    };
    let Some(uniform_bind_group) = uniform_bind_group else {
        return;
    };
    let Some(clouds_config) = clouds_config else {
        return;
    };

    let init_ready = matches!(
        pipeline_cache.get_compute_pipeline_state(pipeline.init_pipeline),
        CachedPipelineState::Ok(_)
    );
    let update_ready = matches!(
        pipeline_cache.get_compute_pipeline_state(pipeline.update_pipeline),
        CachedPipelineState::Ok(_)
    );

    enum Work {
        InitChunk { base_y: u32, rows: u32 },
        Update,
    }

    let work = match *state {
        CloudsState::Loading => {
            if !init_ready {
                return;
            }
            if clouds_config.enabled {
                match init_chunk_range(0) {
                    Some((base_y, rows)) => {
                        *state = CloudsState::Init {
                            next_row: base_y + rows,
                        };
                        Work::InitChunk { base_y, rows }
                    }
                    None => {
                        *state = CloudsState::Update { noise_ready: true };
                        if !update_ready {
                            return;
                        }
                        Work::Update
                    }
                }
            } else if update_ready {
                *state = CloudsState::Update { noise_ready: false };
                Work::Update
            } else {
                return;
            }
        }
        CloudsState::Init { next_row } => {
            if !clouds_config.enabled {
                if update_ready {
                    *state = CloudsState::Update { noise_ready: false };
                    Work::Update
                } else {
                    return;
                }
            } else {
                match init_chunk_range(next_row) {
                    Some((base_y, rows)) => {
                        *state = CloudsState::Init {
                            next_row: base_y + rows,
                        };
                        Work::InitChunk { base_y, rows }
                    }
                    None => {
                        *state = CloudsState::Update { noise_ready: true };
                        if !update_ready {
                            return;
                        }
                        Work::Update
                    }
                }
            }
        }
        CloudsState::Update { noise_ready } => {
            if clouds_config.enabled && !noise_ready {
                *state = CloudsState::Loading;
                return;
            }
            if !update_ready {
                return;
            }
            Work::Update
        }
    };

    let (pipeline_to_run, dispatch_groups) = match work {
        Work::InitChunk { base_y, rows } => {
            let buffer = clouds_uniform_buffer.buffer.get_mut();
            buffer.init_base_y = base_y;
            buffer.init_rows = rows;
            clouds_uniform_buffer
                .buffer
                .write_buffer(&render_device, &render_queue);
            (
                pipeline.init_pipeline,
                (
                    IMAGE_SIZE / WORKGROUP_SIZE,
                    rows.div_ceil(WORKGROUP_SIZE).max(1),
                ),
            )
        }
        Work::Update => {
            let resolution = clouds_config.render_resolution;
            (
                pipeline.update_pipeline,
                (
                    (resolution.x as u32).div_ceil(WORKGROUP_SIZE).max(1),
                    (resolution.y as u32).div_ceil(WORKGROUP_SIZE).max(1),
                ),
            )
        }
    };

    let Some(compute_pipeline) = pipeline_cache.get_compute_pipeline(pipeline_to_run) else {
        return;
    };

    let pass_label = if pipeline_to_run == pipeline.init_pipeline {
        "clouds_init"
    } else {
        "clouds_update"
    };
    let diagnostics = render_context.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let mut pass = render_context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor::default());
    let pass_span = diagnostics.pass_span(&mut pass, pass_label);
    pass.set_bind_group(0, &uniform_bind_group.0, &[]);
    pass.set_bind_group(1, &texture_bind_group.0, &[]);
    pass.set_pipeline(compute_pipeline);
    pass.dispatch_workgroups(dispatch_groups.0, dispatch_groups.1, 1);
    pass_span.end(&mut pass);
    drop(pass);

    if pipeline_to_run == pipeline.update_pipeline {
        if let (Some(clouds_image), Some(gpu_images)) = (clouds_image, gpu_images) {
            if let (Some(current), Some(previous)) = (
                gpu_images.get(&clouds_image.cloud_render_image),
                gpu_images.get(&clouds_image.cloud_render_previous_image),
            ) {
                let size = current.texture.size();
                render_context.command_encoder().copy_texture_to_texture(
                    TexelCopyTextureInfo {
                        texture: &current.texture,
                        mip_level: 0,
                        origin: Origin3d::ZERO,
                        aspect: TextureAspect::All,
                    },
                    TexelCopyTextureInfo {
                        texture: &previous.texture,
                        mip_level: 0,
                        origin: Origin3d::ZERO,
                        aspect: TextureAspect::All,
                    },
                    Extent3d {
                        width: size.width,
                        height: size.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    }
}

pub(crate) struct CloudsComputePlugin;

impl Plugin for CloudsComputePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractResourcePlugin::<CloudsImage>::default());
        app.add_plugins(ExtractResourcePlugin::<CloudsUniform>::default());

        let render_app = app.sub_app_mut(RenderApp);
        render_app.add_systems(
            Render,
            prepare_textures_bind_group.in_set(RenderSystems::PrepareResources),
        );
        render_app.add_systems(
            Render,
            prepare_uniforms_bind_group.in_set(RenderSystems::PrepareResources),
        );
        render_app.add_systems(
            RenderGraph,
            run_clouds_compute_pass
                .in_set(RenderGraphSystems::Render)
                .before(main_opaque_pass_3d),
        );

        render_app.add_systems(
            ExtractSchedule,
            (extract_clouds_config, extract_time, extract_camera_matrices),
        );
    }

    fn finish(&self, app: &mut App) {
        let render_app = app.sub_app_mut(RenderApp);
        render_app.init_resource::<CloudsPipelineResource>();
        render_app.init_resource::<CloudsUniformBuffer>();
        render_app.init_resource::<CloudsState>();
    }
}

fn extract_clouds_config(mut commands: Commands, config: Extract<Res<CloudsConfig>>) {
    commands.insert_resource(**config);
}

fn extract_time(mut commands: Commands, time: Extract<Res<Time>>) {
    commands.insert_resource(**time);
}

fn extract_camera_matrices(mut commands: Commands, camera: Extract<Res<CameraMatrices>>) {
    commands.insert_resource(**camera);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_chunks_cover_whole_image_without_overlap() {
        let mut next_row = 0;
        let mut chunks = 0;
        while let Some((base_y, rows)) = init_chunk_range(next_row) {
            assert_eq!(base_y, next_row);
            assert!(rows > 0);
            assert!(rows <= INIT_CHUNK_ROWS);
            next_row += rows;
            chunks += 1;
        }
        assert_eq!(next_row, IMAGE_SIZE);
        assert!(chunks > 1);
    }
}
