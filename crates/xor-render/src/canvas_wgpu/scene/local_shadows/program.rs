//! 局部阴影迟到程序候选；只有统一Scope成功后才安装，目录COW不重编。
use super::super::{
    pipeline::{raster::ShadowPipelines, ScenePipelines},
    shadow_casters::CasterProgram,
    visibility::IndirectIndexMode,
};
use std::{num::NonZeroU64, sync::Arc};
pub(in crate::canvas_wgpu::scene) struct LocalShadowProgram {
    pub(super) raster_layout: wgpu::BindGroupLayout,
    pub(super) pipeline_count: u32,
    pub(super) direct: [ShadowPipelines; 2],
    pub(super) caster: Option<Arc<CasterProgram>>,
}
pub(in crate::canvas_wgpu::scene) struct LocalShadowProgramStage {
    pub(super) gpu_casters: bool,
    pub(super) index_mode: IndirectIndexMode,
    pub(super) shared: Option<Arc<CasterProgram>>,
}
impl LocalShadowProgram {
    /// 作者影子变体借当前同Owner布局，不创建第二局部影资源域。
    pub(in crate::canvas_wgpu::scene) fn raster_layout(&self) -> &wgpu::BindGroupLayout {
        &self.raster_layout
    }
}
impl LocalShadowProgramStage {
    /// 同批方向候选成功准备后借它的真实Compute Arc，不另造四个相同程序。
    pub(in crate::canvas_wgpu::scene) fn with_shared_caster(
        mut self,
        shared: &Arc<CasterProgram>,
    ) -> Self {
        self.shared = Some(Arc::clone(shared));
        self
    }
    /// 真实六个直接Raster、六个间接Raster以及尚未拥有的四个Compute。
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        6 + if self.gpu_casters {
            6 + if self.shared.is_none() { 4 } else { 0 }
        } else {
            0
        }
    }
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
    ) -> LocalShadowProgram {
        let pipeline_count = self.pipeline_count();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor local shadow same material/instance shader"),
            source: wgpu::ShaderSource::Wgsl(
                crate::canvas_wgpu::scene::alpha_coverage::source::finalize(
                    device,
                    &(super::shader::source(
                        pipelines.storage_instances,
                        pipelines.material_quality,
                    )),
                )
                .into(),
            ),
        });
        let raster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor local shadow raster80"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(80),
                },
                count: None,
            }],
        });
        let direct = std::array::from_fn(|index| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Xor local shadow direct raster"),
                bind_group_layouts: &[
                    Some(&pipelines.uniform_layout),
                    (index == 1).then_some(&pipelines.material_layout),
                    Some(&raster_layout),
                ],
                immediate_size: 0,
            });
            ShadowPipelines::new_with_visibility(
                device,
                &shader,
                &layout,
                pipelines.shadow_depth_bias,
                index == 1,
                false,
                false,
            )
        });
        let caster = self.gpu_casters.then(|| {
            Arc::new(CasterProgram::new_local(
                device,
                pipelines,
                &shader,
                &raster_layout,
                self.index_mode,
                self.shared.as_ref(),
            ))
        });
        LocalShadowProgram {
            pipeline_count,
            raster_layout,
            direct,
            caster,
        }
    }
}
