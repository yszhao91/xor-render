//! 获准目录交换、逐视图Copy与真正GPU阶段；不读取CPU选层替代GPU输出。
use super::{
    super::{
        SceneRenderer,
        visibility::lod::{LodInputBuffers, LodPhase},
    },
    SceneLodPlan,
};
use crate::{
    canvas_wgpu::{WgpuCanvasTarget, uploads::FrameUploads},
    production::{GpuKernelPhase, RenderWorkStats},
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_scene_lod(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: SceneLodPlan,
    ) {
        if let Some(replacement) = plan.replacement {
            self.lod = Some(replacement.create(device));
        }
        if let Some(history_views) = plan.history_views {
            self.lod_view_history.commit(history_views);
        }
        self.lod_active_views.fill(false);
        if plan.params.is_empty() {
            return;
        }
        self.lod_pipelines
            .as_ref()
            .expect("LOD实际Render提交前已预热程序");
        let lod = self.lod.as_ref().expect("LOD共同准入后的目录");
        for (slot, params) in plan.params {
            lod.write_params(encoder, uploads, &params);
            self.lod_active_views[slot] = true;
        }
    }

    pub(in crate::canvas_wgpu::scene) fn encode_mesh_lod(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if !self.lod_active_views.iter().any(|active| *active) {
            return work;
        }
        let Some(lod) = &mut self.lod else {
            return work;
        };
        let pipelines = self
            .lod_pipelines
            .as_ref()
            .expect("有获准LOD视图时已创建管线");
        let [models, _, references, metadata] = self
            .instance_buffers
            .storage_buffers()
            .expect("LOD对象Storage表");
        let input = LodInputBuffers {
            models,
            references,
            metadata,
            bounds: self
                .instance_buffers
                .bounds_buffer()
                .expect("获准世界边界表"),
            leases: self
                .instance_buffers
                .lod_input_leases()
                .expect("获准LOD输入票据"),
        };
        let bindings = lod.bind_inputs_with_hlod(pipelines, input, self.hlod.lod());
        if let Some(program) = &self.terrain_programs {
            lod.bind_terrain(target.device, program, input);
        }
        let phases = lod.phases();
        if !phases.is_empty() {
            bindings.retain_resources(uploads);
        }
        for (slot, active) in self
            .lod_active_views
            .iter()
            .enumerate()
            .filter(|(_, active)| **active)
        {
            debug_assert!(*active);
            let query = self
                .occlusion_consumer
                .binding(slot as u32)
                .zip(self.occlusion_consumer.program.as_deref());
            if let Some((binding, _)) = query {
                binding.retain(uploads);
                self.occlusion_consumer.mark_encoded(slot as u32);
            }
            for phase in phases {
                let (kernel, level) = match *phase {
                    LodPhase::Select => (GpuKernelPhase::MeshLodSelect, 0),
                    LodPhase::CullScan => (GpuKernelPhase::MeshLodCountScan, 0),
                    LodPhase::Scan(level) => (GpuKernelPhase::MeshLodScanLevels, level),
                    LodPhase::Scatter => (GpuKernelPhase::MeshLodScatterVisible, 0),
                    LodPhase::Arguments => (GpuKernelPhase::MeshLodWriteArguments, 0),
                };
                let timestamp_query =
                    self.gpu_timer
                        .begin_kernel(target.encoder, kernel, slot as u32, level);
                lod.encode_phase_with_occlusion(
                    target.encoder,
                    pipelines,
                    &bindings,
                    slot as u32,
                    *phase,
                    target.device.limits().max_compute_workgroups_per_dimension,
                    query,
                );
                self.gpu_timer.end_kernel(target.encoder, timestamp_query);
                if *phase == LodPhase::Select {
                    let terrain = lod.encode_terrain(
                        target.encoder,
                        uploads,
                        slot as u32,
                        target.device.limits().max_compute_workgroups_per_dimension,
                    );
                    work.compute_dispatches += terrain.compute_dispatches;
                    work.pipeline_bind_calls += terrain.pipeline_bind_calls;
                    work.resource_bind_calls += terrain.resource_bind_calls;
                }
                work.compute_dispatches += 1;
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls +=
                    1 + u32::from(query.is_some() && *phase == LodPhase::CullScan);
            }
            work.visibility_candidates += u64::from(lod.candidate_count());
        }
        // 候选数不是实际可见数或执行primitive数，后者只由明确GPU回读验收报告。
        work
    }
}
