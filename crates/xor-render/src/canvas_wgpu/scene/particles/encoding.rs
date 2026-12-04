//! 实际Compute与indirect billboards；CPU既不遍历粒子也不读存活数控制draw。
use super::ParticleState;
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{
        scene::{post_pipeline::set_viewport, targets::FrameTargets},
        uploads::FrameUploads,
        views::FrameViewsPlan,
    },
    production::RenderWorkStats,
};
impl ParticleState {
    pub(in crate::canvas_wgpu) fn simulate(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        compact: bool,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if self.current.is_empty() {
            return work;
        }
        let programs = self.programs.as_ref().expect("实际粒子程序已准入");
        if compact {
            for b in &self.current {
                encoder.clear_buffer(&b.buffers.indirect.buffer, 4, Some(4));
            }
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(if compact {
                "Xor particle actual compact"
            } else {
                "Xor particle fixed-step simulate"
            }),
            timestamp_writes: None,
        });
        pass.set_pipeline(if compact {
            &programs.compact
        } else {
            &programs.simulate
        });
        for b in &self.current {
            for l in b.buffers.leases() {
                uploads.retain_frame_resource(l.clone());
            }
            pass.set_bind_group(0, if compact { &b.compact } else { &b.simulation }, &[]);
            pass.dispatch_workgroups(b.emitter.parameters.capacity.div_ceil(64), 1, 1);
            work.compute_dispatches += 1;
            work.resource_bind_calls += 1;
            if compact {
                b.encoded.store(true, std::sync::atomic::Ordering::Release);
            }
        }
        let retained = self.programs.clone();
        drop(pass);
        encoder.on_submitted_work_done(move || drop(retained));
        work.pipeline_bind_calls = 1;
        work
    }
    pub(in crate::canvas_wgpu) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        reactive: bool,
    ) -> RenderWorkStats {
        if self.current.is_empty() {
            return Default::default();
        }
        let programs = self.programs.as_ref().expect("原联合PSO准入");
        let rv = targets.reactive_views();
        if reactive && rv.is_none() {
            return Default::default();
        }
        let color = if reactive {
            rv.unwrap().source
        } else {
            targets.hdr_attachment()
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(if reactive {
                "Xor actual particle TAA coverage"
            } else {
                "Xor additive HDR particle indirect"
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                resolve_target: if reactive {
                    None
                } else {
                    targets.hdr_resolve_target()
                },
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(if reactive {
            &programs.reactive
        } else {
            &programs.draw
        });
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            ..Default::default()
        };
        for v in views
            .views()
            .iter()
            .filter(|v| v.profile != RenderCanvasProfile::Cad && (!reactive || v.temporal_aa))
        {
            set_viewport(&mut pass, v.rect);
            for b in self
                .current
                .iter()
                .filter(|b| b.emitter.layers.bits() & v.cull_mask != 0)
            {
                for l in b.buffers.leases() {
                    uploads.retain_frame_resource(l.clone());
                }
                pass.set_bind_group(0, &b.draw[v.output_slot as usize], &[]);
                pass.draw_indirect(&b.buffers.indirect.buffer, 0);
                work.draw_calls += 1;
                work.indirect_draw_calls += 1;
                work.resource_bind_calls += 1;
            }
        }
        targets.retain_resources(uploads);
        drop(pass);
        let retained = self.programs.clone();
        encoder.on_submitted_work_done(move || drop(retained));
        work
    }
}
