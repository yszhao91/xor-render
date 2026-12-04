//! 输出immutable候选HDR；每validview都写，非TAA/CAD通过原current色。
use super::super::super::{SceneRenderer, targets::FrameTargets};
use crate::{
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn encode_temporal_aa(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        let Some(bindings) = &self.temporal_aa.bindings else {
            return Default::default();
        };
        bindings.retain(uploads);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor HDR temporal AA immutable resolve"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: bindings.color.candidate_color().1,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(
            &self
                .temporal_aa
                .program
                .as_ref()
                .expect("已发布真实TAA程序")
                .pipeline,
        );
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            ..Default::default()
        };
        for view in views.views() {
            super::super::super::post_pipeline::set_viewport(&mut pass, view.rect);
            pass.set_bind_group(
                0,
                &bindings.gpu,
                &[bindings.color.view_offset(view.output_slot)],
            );
            pass.draw(0..3, 0..1);
            work.resource_bind_calls += 1;
            work.fullscreen();
        }
        drop(pass);
        self.mark_temporal_color_resolved();
        debug_assert_eq!(
            [targets.width, targets.height],
            [
                bindings.color.candidate_color().0.width(),
                bindings.color.candidate_color().0.height()
            ]
        );
        work
    }
}
