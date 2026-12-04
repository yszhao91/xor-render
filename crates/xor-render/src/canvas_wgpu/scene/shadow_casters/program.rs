//! 同renderer固定的caster程序；目录COW只克隆程序，不重建十个PSO。
use super::super::{
    pipeline::{ScenePipelines, raster::ShadowPipelines},
    visibility::{IndirectIndexMode, compute::VisibilityCompute, raster::draw_layout},
};

pub(in crate::canvas_wgpu::scene) struct CasterProgram {
    pub(super) device: wgpu::Device,
    pub(super) compute: std::sync::Arc<VisibilityCompute>,
    pub(super) draw_layout: wgpu::BindGroupLayout,
    pub(super) shadows: [ShadowPipelines; 2],
    pub(super) mode: IndirectIndexMode,
    pub(super) dispatch_limit: u32,
    // 捕获实际Scene程序依赖，不把数值配置或跨Instance Device Eq当作来源证明。
    // 当前renderer配置与内置Shader固定；任意作者Shader替换不属于这个缓存合同。
    pub(super) _scene_dependencies: (
        wgpu::ShaderModule,
        wgpu::BindGroupLayout,
        wgpu::BindGroupLayout,
        Option<wgpu::BindGroupLayout>,
    ),
}

impl CasterProgram {
    /// 仅由Root的同renderer编译事务调用；错误Scope成功后才发布候选Arc。
    /// 不分配目录Buffer、输入BG或资源票据；原raw设备入口保持兼容。
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
        mode: IndirectIndexMode,
    ) -> Self {
        let draw_layout = draw_layout(device);
        let shadows = std::array::from_fn(|index| {
            let masked = index == 1;
            let raster_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Xor independent shadow caster raster layout"),
                bind_group_layouts: &[
                    Some(&pipelines.uniform_layout),
                    masked.then_some(&pipelines.material_layout),
                    pipelines.shadow_raster_layout(),
                    Some(&draw_layout),
                ],
                immediate_size: 0,
            });
            ShadowPipelines::new_with_visibility(
                device,
                &pipelines.shader,
                &raster_layout,
                pipelines.shadow_depth_bias,
                masked,
                true,
                pipelines.shadow_cascades,
            )
        });
        Self {
            device: device.clone(),
            compute: std::sync::Arc::new(VisibilityCompute::new_shadow(device, mode)),
            draw_layout,
            shadows,
            mode,
            dispatch_limit: device.limits().max_compute_workgroups_per_dimension,
            _scene_dependencies: (
                pipelines.shader.clone(),
                pipelines.uniform_layout.clone(),
                pipelines.material_layout.clone(),
                pipelines.shadow_raster_layout().cloned(),
            ),
        }
    }

    /// Buffer/BG只能由该实际程序创建时的设备生成，不接受外部Device配对。
    pub(in crate::canvas_wgpu::scene) fn device(&self) -> &wgpu::Device {
        &self.device
    }
}
