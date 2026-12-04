//! 局部影只新增对应矩阵域Raster；既有方向影Compute可按真实Arc共享。
use super::{
    super::{
        pipeline::{ScenePipelines, raster::ShadowPipelines},
        visibility::{IndirectIndexMode, compute::VisibilityCompute, raster::draw_layout},
    },
    program::CasterProgram,
};
use std::sync::Arc;
impl CasterProgram {
    pub(in crate::canvas_wgpu::scene) fn new_local(
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
        shader: &wgpu::ShaderModule,
        raster: &wgpu::BindGroupLayout,
        mode: IndirectIndexMode,
        shared: Option<&Arc<Self>>,
    ) -> Self {
        let draw_layout = draw_layout(device);
        let shadows = std::array::from_fn(|index| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Xor local shadow caster raster"),
                bind_group_layouts: &[
                    Some(&pipelines.uniform_layout),
                    (index == 1).then_some(&pipelines.material_layout),
                    Some(raster),
                    Some(&draw_layout),
                ],
                immediate_size: 0,
            });
            ShadowPipelines::new_with_visibility(
                device,
                shader,
                &layout,
                pipelines.shadow_depth_bias,
                index == 1,
                true,
                false,
            )
        });
        Self {
            device: device.clone(),
            compute: shared.map_or_else(
                || Arc::new(VisibilityCompute::new_shadow(device, mode)),
                |p| {
                    assert_eq!(p.mode, mode, "共享caster计算必须同索引ABI");
                    Arc::clone(&p.compute)
                },
            ),
            draw_layout,
            shadows,
            mode,
            dispatch_limit: device.limits().max_compute_workgroups_per_dimension,
            _scene_dependencies: (
                shader.clone(),
                pipelines.uniform_layout.clone(),
                pipelines.material_layout.clone(),
                Some(raster.clone()),
            ),
        }
    }
}
