//! 身份写入、可见命令生成和原页硬件重建均在 ScreenSurface 的同一编码器内有序执行。
use super::{Kernel, Replay};
use crate::canvas_wgpu::{
    scene::{draw_routes::SceneDrawRoutes, SceneRenderer},
    uploads::FrameUploads,
};
use crate::production::RenderWorkStats;
use std::ops::Range;

impl Replay {
    fn index(&self, routes: SceneDrawRoutes<'_>, bin: u32) -> usize {
        let lod = matches!(routes, SceneDrawRoutes::Lod(..));
        bin as usize + if lod { self.lod_start } else { 0 }
    }

    // 同一 run 里不能混用实验入口和原入口，两个阶段按相同的冷目录做决定。
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn supports(
        &self,
        routes: SceneDrawRoutes<'_>,
        mut bins: Range<u32>,
    ) -> bool {
        bins.all(|i| self.spans[self.index(routes, i)].capacity != 0)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "同一物理页在预写和重建中借用原有路由与提交凭证"
    )]
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn draw(
        &self,
        scene: &SceneRenderer,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
        routes: SceneDrawRoutes<'_>,
        bins: Range<u32>,
        view: usize,
        record: bool,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if !record {
            // first_instance 指向组记录，位置/UV/法线仍从原页原索引读取。
            let a = self.alloc;
            pass.set_vertex_buffer(
                1,
                if a.slots == 1 {
                    self.groups.slice(..)
                } else {
                    self.scratch.slice(a.header..)
                },
            );
            // 全屏计时不插入统计查询。每份新目录只记录首次进入间接重建。
            #[cfg(debug_assertions)]
            if !self.traced.load(std::sync::atomic::Ordering::Relaxed)
                && !self.traced.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                eprintln!("[WindReplayActive] indirect_count=true");
            }
        }
        for bin in bins {
            let span = self.spans[self.index(routes, bin)];
            if record {
                pass.set_bind_group(2, &self.span_group, &[span.offset]);
                work.resource_bind_calls += 1;
                if routes.indirect() {
                    routes.draw(pass, view, bin as usize, false, uploads);
                    work.indirect_indexed(1);
                } else {
                    let geom = routes.geometry(&scene.mesh, bin as usize);
                    let batch = &scene.mesh.batches[routes.base_batch(&scene.mesh, bin as usize)];
                    pass.draw_indexed(geom.triangles.clone(), 0, batch.instances.clone());
                    work.indexed(
                        geom.triangles.end - geom.triangles.start,
                        batch.instances.end - batch.instances.start,
                        false,
                    );
                }
            } else {
                let first = u64::from(span.first);
                pass.multi_draw_indexed_indirect_count(
                    &self.commands,
                    first * u64::from(self.alloc.slots) * 20,
                    &self.scratch,
                    (first + 1) * self.alloc.counter_stride - 4,
                    span.capacity * self.alloc.slots,
                );
                work.indirect_indexed_count(span.capacity * self.alloc.slots);
            }
        }
        work
    }

    pub(in crate::canvas_wgpu::scene::surface_outputs) fn gather(
        &self,
        kernel: &Kernel,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        group: &wgpu::BindGroup,
        view: &wgpu::TextureView,
        work: &mut RenderWorkStats,
    ) {
        uploads.retain_frame_resource(self.lease.clone());
        // 未使用的间接命令不被计数引用，只有 claim 和 count 需要逐帧清零。
        encoder.clear_buffer(&self.scratch, 0, Some(self.alloc.header));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor wind visibility gather"),
            timestamp_writes: None,
        });
        let texture = view.texture();
        pass.set_pipeline(&kernel.gather);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(texture.width().div_ceil(8), texture.height().div_ceil(8), 1);
        work.pipeline_bind_calls += 1;
        work.resource_bind_calls += 1;
        work.compute_dispatches += 1;
        if let Some(emit) = &kernel.emit {
            pass.set_pipeline(emit);
            pass.dispatch_workgroups((self.groups.size() / 16).div_ceil(64) as u32, 1, 1);
            work.pipeline_bind_calls += 1;
            work.compute_dispatches += 1;
        }
    }
}
