//! 按真实视图请求准备共享表面；深度、法线与身份使用同一最近样本。
mod author;
mod bindings;
mod control;
mod draw;
mod dynamic;
mod identity;
mod import_resources;
mod motion_bindings;
mod motion_layout;
mod wind_counts;
pub(super) use motion_layout::create_with_wind;
mod motion_limits;
mod native;
mod retirement;
pub(in crate::canvas_wgpu::scene) use native::validate_outputs as validate_native_outputs;
mod ordered;
mod phase_pages;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use phase_pages::test_producer;
mod planning;
mod programs;
mod raster;
#[cfg(all(test, debug_assertions))]
pub(in crate::canvas_wgpu::scene) use raster::guard_terrain_inputs;
#[cfg(all(test, debug_assertions))]
pub(in crate::canvas_wgpu::scene) use raster::observe_terrain;
pub(in crate::canvas_wgpu::scene) mod replay;
mod resolve;
mod resolve_execution;
mod shader;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use shader::source_for_quality_layout as test_author_surface_source;
mod staging;
mod temporal_limits;
#[cfg(test)]
mod test_access;
#[cfg(test)]
mod tests;
pub(in crate::canvas_wgpu::scene) mod wind;

pub(in crate::canvas_wgpu::scene) use dynamic::DynamicSurfaceProgram;
pub(in crate::canvas_wgpu) use identity::SourceIdentityBuffer;
pub(in crate::canvas_wgpu) use planning::SceneSurfacePlan;
pub(in crate::canvas_wgpu) use staging::PreparedSurfaceProgram;

use crate::canvas::CanvasAuxiliaryOutputs;
use programs::{ResolveProgram, SurfaceOutputProgram, SurfaceProducerProgram};
use std::sync::Arc;

/// 缓存有界实际程序句柄；关闭初值不创建PSO、附件或身份Buffer。
pub(in crate::canvas_wgpu) struct SurfaceOutputState {
    native_line_programs: [Option<native::NativeLineProgram>; 2],
    producers: [Option<Arc<SurfaceProducerProgram>>; 16],
    wind_producers: [Option<std::sync::Arc<programs::SurfaceProducerProgram>>; 32],
    wind_author_producers: [Option<std::sync::Arc<programs::SurfaceProducerProgram>>; 32],
    dynamic_producers: [Option<Arc<SurfaceProducerProgram>>; 16],
    author_producers: [Option<Arc<SurfaceProducerProgram>>; 16],
    author_dynamic_producers: [Option<Arc<SurfaceProducerProgram>>; 16],
    resolves: [Option<Arc<ResolveProgram>>; 32],
    programs: [Option<SurfaceOutputProgram>; 32],
    resolve_bindings: Option<bindings::ResolveBindings>,
    pages: Option<phase_pages::Pages>,
    replay: Option<replay::Replay>,
    motion_bindings: Option<motion_bindings::MotionBindings>,
}

impl SurfaceOutputState {
    pub(in crate::canvas_wgpu) fn new() -> Self {
        Self {
            native_line_programs: std::array::from_fn(|_| None),
            producers: std::array::from_fn(|_| None),
            wind_producers: std::array::from_fn(|_| None),
            wind_author_producers: std::array::from_fn(|_| None),
            dynamic_producers: std::array::from_fn(|_| None),
            author_producers: std::array::from_fn(|_| None),
            author_dynamic_producers: std::array::from_fn(|_| None),
            resolves: std::array::from_fn(|_| None),
            programs: std::array::from_fn(|_| None),
            resolve_bindings: None,
            pages: None,
            replay: None,
            motion_bindings: None,
        }
    }

    pub(in crate::canvas_wgpu) fn prepared_pipeline_count(&self) -> u32 {
        self.native_line_programs.iter().flatten().count() as u32
            + self
                .producers
                .iter()
                .flatten()
                .map(|p| p.pipeline_count())
                .sum::<u32>()
            + self.wind_builtin_count()
            + self.resolves.iter().flatten().count() as u32
            + self
                .dynamic_producers
                .iter()
                .flatten()
                .map(|p| p.pipeline_count())
                .sum::<u32>()
    }

    pub(super) fn supports_transmission(
        &self,
        mesh: &super::mesh::SceneMesh,
        outputs: CanvasAuxiliaryOutputs,
    ) -> bool {
        let program = &self.program(outputs, true).producer;
        // 使用装配阶段按 glass 标志建立的透射目录，避免每个视图重扫不透明批次。
        mesh.glass.iter().all(|draw| {
            mesh.batches[draw.batch]
                .material_key
                .program_digest()
                .is_some_and(|id| !program.passthrough.contains(&id))
        })
    }
    pub(super) fn complete(
        &self,
        outputs: CanvasAuxiliaryOutputs,
        key: &super::materials::MaterialBindingKey,
        raster: u8,
    ) -> bool {
        let Some(id) = key.program_digest() else {
            return true;
        };
        self.program(outputs, true)
            .producer
            .specialized
            .get(&(
                id,
                import_resources::family(key),
                key.control_key().is_some(),
                raster,
            ))
            .is_some_and(|v| v.complete)
    }
    fn program(&self, outputs: CanvasAuxiliaryOutputs, temporal_aa: bool) -> &SurfaceOutputProgram {
        self.programs[programs::resolve_key(outputs, temporal_aa)]
            .as_ref()
            .expect("共享表面程序必须先通过真实设备整批准入")
    }

    fn identity_layout(&self) -> &wgpu::BindGroupLayout {
        self.producers
            .iter()
            .chain(&self.author_producers)
            .flatten()
            .find(|p| p.outputs.object_id)
            .expect("身份请求须先发布ID生产程序")
            .identity_layout
            .as_ref()
    }
}
