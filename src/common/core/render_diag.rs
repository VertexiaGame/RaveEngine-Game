use bevy::prelude::*;
use bevy::render::renderer::{RenderGraph, RenderGraphSystems};
use bevy::render::{Render, RenderApp, RenderSystems};
use std::time::Instant;

pub struct RenderCpuDiagnosticsPlugin;

pub fn enabled_by_env() -> bool {
    matches!(
        std::env::var("VERTIGO_RENDER_CPU_DIAG")
            .unwrap_or_default()
            .trim()
            .to_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

impl Plugin for RenderCpuDiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<RenderCpuTiming>()
            .add_systems(
                RenderGraph,
                (
                    begin_graph_timing.in_set(RenderGraphSystems::Begin),
                    end_graph_timing.in_set(RenderGraphSystems::Finish),
                ),
            )
            .add_systems(
                Render,
                (
                    mark::<0>.before(RenderSystems::ExtractCommands),
                    mark::<1>.after(RenderSystems::ExtractCommands),
                    mark::<2>.after(RenderSystems::PrepareMeshes),
                    mark::<3>.after(RenderSystems::CreateViews),
                    mark::<4>.after(RenderSystems::Specialize),
                    mark::<5>.after(RenderSystems::PrepareViews),
                    mark::<6>.after(RenderSystems::Queue),
                    mark::<7>.after(RenderSystems::PhaseSort),
                    mark::<8>.after(RenderSystems::PrepareResources),
                    mark::<9>.after(RenderSystems::PrepareResourcesBatchPhases),
                    mark::<10>.after(RenderSystems::PrepareResourcesWritePhaseBuffers),
                    mark::<11>.after(RenderSystems::PrepareResourcesCollectPhaseBuffers),
                    mark::<12>.after(RenderSystems::PrepareResourcesFlush),
                    mark::<13>.after(RenderSystems::PrepareBindGroups),
                    mark::<14>.after(RenderSystems::Render),
                    report_render_end.after(RenderSystems::PostCleanup),
                ),
            );
    }
}

const SLOT_NAMES: [&str; 15] = [
    "Extract",
    "Assets+Meshes",
    "CreateViews",
    "Specialize",
    "PrepareViews",
    "Queue",
    "PhaseSort",
    "PrepareResources",
    "BatchPhases",
    "WritePhaseBuffers",
    "CollectPhaseBuffers",
    "Flush",
    "BindGroups",
    "Render",
    "Cleanup",
];

#[derive(Resource, Default)]
struct RenderCpuTiming {
    start: Option<Instant>,
    last: Option<Instant>,
    totals: [f32; 15],
    elapsed: f32,
    graph_start: Option<Instant>,
    graph_elapsed: f32,
    frames: u32,
}

fn mark<const SLOT: usize>(mut timing: ResMut<RenderCpuTiming>) {
    let now = Instant::now();
    if SLOT == 0 {
        timing.start = Some(now);
    } else if let Some(last) = timing.last {
        timing.totals[SLOT - 1] += (now - last).as_secs_f32();
    }
    timing.last = Some(now);
}

fn begin_graph_timing(mut timing: ResMut<RenderCpuTiming>) {
    timing.graph_start = Some(Instant::now());
}

fn end_graph_timing(mut timing: ResMut<RenderCpuTiming>) {
    if let Some(start) = timing.graph_start.take() {
        timing.graph_elapsed += start.elapsed().as_secs_f32();
    }
}

fn report_render_end(mut timing: ResMut<RenderCpuTiming>) {
    let Some(start) = timing.start.take() else {
        return;
    };
    timing.last = None;
    timing.elapsed += start.elapsed().as_secs_f32();
    timing.frames += 1;
    if timing.frames >= 60 {
        let frames = timing.frames as f32;
        let mut line = String::new();
        for (name, total) in SLOT_NAMES.iter().zip(timing.totals.iter()) {
            line.push_str(&format!(" {name}={:.2}", total * 1000.0 / frames));
        }
        info!(
            "RENDER_CPU: total={:.2}ms graph={:.2}ms submit+present={:.2}ms{}",
            timing.elapsed * 1000.0 / frames,
            timing.graph_elapsed * 1000.0 / frames,
            (timing.elapsed - timing.graph_elapsed - timing.totals[..13].iter().sum::<f32>())
                * 1000.0
                / frames,
            line
        );
        timing.totals = [0.0; 15];
        timing.elapsed = 0.0;
        timing.graph_elapsed = 0.0;
        timing.frames = 0;
    }
}
