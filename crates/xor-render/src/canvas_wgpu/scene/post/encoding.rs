//! 真实Bloom、Tone与空间AA编码；每个Canvas的采样/输出身份保持独立。
use super::super::{post_pipeline, targets::FrameTargets};
use super::{PostBindings, PostProcessor};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{WgpuCanvasTarget, uploads::FrameUploads, views::FrameViewsPlan},
    production::{ProductionPass, RenderWorkStats},
};

impl PostProcessor {
    pub(in crate::canvas_wgpu::scene) fn bloom_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        bindings: &PostBindings,
        views: &FrameViewsPlan,
        production_pass: ProductionPass,
    ) -> RenderWorkStats {
        let (target, pipeline, bind_group, label) = match production_pass {
            ProductionPass::BloomExtract => (
                &targets.bloom_a,
                &self.extract,
                &bindings.extract,
                "Xor bloom extract",
            ),
            ProductionPass::BloomBlurHorizontal => (
                &targets.bloom_b,
                &self.horizontal,
                &bindings.horizontal,
                "Xor bloom horizontal blur",
            ),
            ProductionPass::BloomBlurVertical => (
                &targets.bloom_a,
                &self.vertical,
                &bindings.vertical,
                "Xor bloom vertical blur",
            ),
            _ => return Default::default(),
        };
        bindings.retain_resources(uploads);
        post_pipeline::draw_fullscreen(
            encoder,
            target,
            None,
            pipeline,
            bind_group,
            views.requests(),
            (targets.width, targets.height),
            label,
            false,
            self.draw_stride(bindings, views),
            false,
        )
    }

    pub(in crate::canvas_wgpu::scene) fn tonemap(
        &self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        bindings: &PostBindings,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        bindings.retain_resources(uploads);
        if let Some(perceptual) = &bindings.perceptual {
            // CAD在SpatialAa阶段直接Tone到宿主，不读8位中间纹理，保留原细线与颜色。
            post_pipeline::draw_fullscreen(
                target.encoder,
                perceptual,
                None,
                self.tonemap_perceptual
                    .as_ref()
                    .expect("FXAA模式已创建感知Tone管线"),
                &bindings.tonemap,
                views.requests(),
                (target.width, target.height),
                "Xor perceptual tonemap",
                false,
                self.uniform_stride,
                true,
            )
        } else {
            post_pipeline::draw_fullscreen(
                target.encoder,
                target.color_view,
                target.resolve_target,
                &self.tonemap,
                &bindings.tonemap,
                views.requests(),
                (target.width, target.height),
                "Xor HDR tonemap",
                true,
                self.draw_stride(bindings, views),
                false,
            )
        }
    }

    pub(in crate::canvas_wgpu::scene) fn spatial_aa(
        &self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        bindings: &PostBindings,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        bindings.retain_resources(uploads);
        let aa = bindings
            .aa
            .as_ref()
            .expect("SpatialAa必须已准入真实感知颜色附件");
        let mut pass = target
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Xor per-canvas spatial AA"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.color_view,
                    resolve_target: target.resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        let mut work = RenderWorkStats::default();
        for view in views.views() {
            let (pipeline, bind_group) = if view.profile == RenderCanvasProfile::Cad
                || self.debug_view != crate::production::DebugViewMode::Lit
            {
                (&self.tonemap, &bindings.tonemap)
            } else {
                (
                    self.spatial_aa
                        .as_ref()
                        .expect("FXAA模式已创建实际滤波管线"),
                    aa,
                )
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind_group, &[view.output_slot * self.uniform_stride]);
            post_pipeline::set_fullscreen_scissor(
                &mut pass,
                view.rect,
                (target.width, target.height),
            );
            pass.draw(0..3, 0..1);
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls += 1;
            work.fullscreen();
        }
        work
    }
}
