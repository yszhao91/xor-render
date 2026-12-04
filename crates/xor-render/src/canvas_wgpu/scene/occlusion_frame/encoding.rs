//! 三个真实Pass只消费已提交producer；M2在实际可见性Count读取同帧HZB，图先执行本producer。
use super::super::{
    SceneRenderer,
    occlusion::{PyramidTimestamps, SeedInputBuffers},
};
use crate::{
    canvas_wgpu::{WgpuCanvasTarget, uploads::FrameUploads, views::FrameViewsPlan},
    production::{GpuKernelPhase, RenderWorkStats},
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn encode_occlusion_selection(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        assert!(
            self.occlusion.has_seed_selection(),
            "实际图中Selection必须已有非空获准目录"
        );
        let query = self
            .gpu_timer
            .reserve_kernel(GpuKernelPhase::OcclusionSeedSelection, 0, 0);
        let timestamps = self.gpu_timer.compute_pass_timestamps(query, true, true);
        let [transforms, appearances, references, metadata] = self
            .instance_buffers
            .storage_buffers()
            .expect("获准Storage producer");
        let materials = self
            .instance_buffers
            .material_buffer()
            .expect("Storage实际材质参数表");
        let dispatches = self.occlusion.encode_selection(
            target.device,
            target.encoder,
            uploads,
            SeedInputBuffers {
                read_leases: [
                    self.instance_buffers.storage_leases().expect("M1四表票据")[2],
                    self.instance_buffers.storage_leases().expect("M1四表票据")[3],
                    self.instance_buffers.material_lease().expect("M1参数票据"),
                ],
                transforms,
                appearances,
                references,
                metadata,
                materials,
            },
            timestamps,
        );
        RenderWorkStats {
            compute_dispatches: dispatches,
            pipeline_bind_calls: dispatches,
            resource_bind_calls: u32::from(dispatches != 0),
            ..Default::default()
        }
    }

    /// 每个view实际RenderPass查询，不以CPU候选数宣称已绘制instance/triangle。
    pub(in crate::canvas_wgpu::scene) fn encode_occlusion_depth(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        assert!(
            self.occlusion.has_render_work(),
            "实际图中Depth必须已有获准视图"
        );
        let mut work = RenderWorkStats::default();
        for view in views.views() {
            let slot = view.output_slot as usize;
            let query =
                self.gpu_timer
                    .reserve_kernel(GpuKernelPhase::OcclusionDepth, slot as u32, 0);
            let timestamps = self
                .gpu_timer
                .compute_pass_timestamps(query, true, true)
                .map(|w| wgpu::RenderPassTimestampWrites {
                    query_set: w.query_set,
                    beginning_of_pass_write_index: w.beginning_of_pass_write_index,
                    end_of_pass_write_index: w.end_of_pass_write_index,
                });
            // 与HDR light_binding完全同一当前slot资源，保持实际SceneUniform动态offset。
            let group = self
                .local_lighting
                .bindings
                .get(slot)
                .unwrap_or(&self.uniform_bind_group);
            group.retain_resources(uploads);
            let draws = self.occlusion.encode_depth(
                target.encoder,
                uploads,
                slot as u32,
                group.gpu(),
                self.view_uniforms.offset(view.output_slot),
                &self.geometry_pages,
                timestamps,
            );
            work.draw_calls += draws;
            work.indexed_draw_calls += draws;
            work.indirect_indexed_draw_calls += draws;
            work.pipeline_bind_calls += draws;
            // 每个物理bin确实绑定其VB/IB；零instance的间接命令也已编码。
            work.geometry_page_bind_calls += draws;
            // 真实setBindGroup(scene)一次；每bin另有一个drawBases动态绑定。
            work.resource_bind_calls += 1 + draws;
        }
        work
    }

    /// 所有Depth已写完；每个view的首/末真实recipe写完整Pyramid阶段查询。
    pub(in crate::canvas_wgpu::scene) fn encode_occlusion_pyramid(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        assert!(
            self.occlusion.has_render_work(),
            "实际图中HZB必须已有获准视图"
        );
        let mut work = RenderWorkStats::default();
        for view in views.views() {
            let slot = view.output_slot as usize;
            let query =
                self.gpu_timer
                    .reserve_kernel(GpuKernelPhase::OcclusionPyramid, slot as u32, 0);
            let timestamps = self
                .gpu_timer
                .compute_pass_timestamps(query, true, true)
                .map(|w| PyramidTimestamps {
                    query_set: w.query_set,
                    beginning: w.beginning_of_pass_write_index.expect("首真实recipe"),
                    end: w.end_of_pass_write_index.expect("末真实recipe"),
                });
            let dispatches =
                self.occlusion
                    .encode_pyramid(encoder, uploads, slot as u32, timestamps);
            work.compute_dispatches += dispatches;
            work.pipeline_bind_calls += dispatches;
            work.resource_bind_calls += dispatches;
        }
        work
    }
}
