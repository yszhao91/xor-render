//! ScreenSurface 内部的可见性子通道。身份纹理和深度都走原附件池与提交租约。
use super::super::programs::SurfaceProducerProgram;
use super::*;

impl SceneRenderer {
    pub(super) fn wind_id_prepass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        display_style: CanvasDisplayStyle,
        program: &SurfaceProducerProgram,
    ) -> (RenderWorkStats, bool) {
        let auxiliary = targets.auxiliary.as_ref().unwrap();
        let Some(ids) = auxiliary.wind_ids() else {
            return Default::default();
        };
        let kernel = self
            .pipelines
            .split
            .as_ref()
            .and_then(|p| p.replay.as_ref());
        if self.mesh.wind_recipes.is_empty()
            || (kernel.is_some() && self.surface_outputs.replay.is_none())
        {
            return Default::default();
        }
        let mut work = RenderWorkStats::default();
        #[cfg(debug_assertions)]
        let mut stats = super::super::super::gpu_timing::raster::RasterStudy::new(
            uploads,
            self.diagnostics.frame_index,
            "WindVisibility",
        );
        // 单独结束本次 render pass 后，身份才可以作为只读纹理使用。各视口用绝对像素寻址。
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor wind visibility (instance, primitive)"),
            color_attachments: &[Some(clear_color(ids))],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: auxiliary.views().depth_source,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CAMERA_DEPTH_CLEAR),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for view in views.views().iter().filter(|v| {
            !v.auxiliary_outputs.is_empty()
                && v.profile != RenderCanvasProfile::Cad
                && (v.profile == RenderCanvasProfile::Game
                    || display_style == CanvasDisplayStyle::Shaded)
        }) {
            super::super::super::post_pipeline::set_viewport(&mut pass, view.rect);
            self.bind_instance_attributes(&mut pass, uploads);
            self.surface_outputs.motion_bindings.as_ref().unwrap().bind(
                &mut pass,
                uploads,
                view.output_slot,
            );
            let (group, offsets) = self.main_layer_lighting_for_view(view.output_slot, 2);
            pass.set_bind_group(4, group, offsets);
            self.retain_main_layer_lighting(view.output_slot, 2, uploads);
            work.resource_bind_calls += 2;
            work += self.draw_surface_output_routes(
                &mut pass,
                uploads,
                CanvasDisplayStyle::Shaded,
                view,
                program,
                true,
                #[cfg(debug_assertions)]
                stats.as_mut(),
            );
        }
        drop(pass);
        #[cfg(debug_assertions)]
        if let Some(stats) = stats {
            stats.finish(encoder);
        }
        if let (Some(k), Some(r)) = (kernel, &self.surface_outputs.replay) {
            let group = self
                .surface_outputs
                .motion_bindings
                .as_ref()
                .unwrap()
                .gather
                .as_ref()
                .unwrap();
            r.gather(k, encoder, uploads, group, ids, &mut work);
        }
        (work, true)
    }
}
