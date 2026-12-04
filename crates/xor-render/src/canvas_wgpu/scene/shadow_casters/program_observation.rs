//! 仅观察真实程序句柄；Arc身份与native命令消费者寿命是两项不同证据。
use super::CasterProgram;

impl CasterProgram {
    /// 顺序是Count、Scan、Scatter、Args，返回真实PSO的强句柄。
    pub(in crate::canvas_wgpu::scene) fn test_compute_pipelines(
        &self,
    ) -> [wgpu::ComputePipeline; 4] {
        [
            self.compute.cull.clone(),
            self.compute.scan.clone(),
            self.compute.scatter.clone(),
            self.compute.arguments.clone(),
        ]
    }

    /// Opaque/Mask各有正面、镜像、双面三种；不增加观察用PSO。
    pub(in crate::canvas_wgpu::scene) fn test_raster_pipelines(&self) -> [wgpu::RenderPipeline; 6] {
        std::array::from_fn(|index| {
            let variant = index % 3;
            self.shadows[index / 3]
                .get(variant == 2, variant == 1)
                .clone()
        })
    }

    /// 顺序是Compute输入布局、Shadow G3可见来源布局。
    pub(in crate::canvas_wgpu::scene) fn test_layouts(&self) -> [wgpu::BindGroupLayout; 2] {
        [self.compute.layout.clone(), self.draw_layout.clone()]
    }
}
