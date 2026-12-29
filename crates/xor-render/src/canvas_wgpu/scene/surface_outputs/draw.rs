//! 重放主图真实不透明集合；同版物理页、可见目录与Count兼容段，不生成另一个筛选器。
use super::super::{pipeline::passes::CAMERA_DEPTH_CLEAR, targets::FrameTargets, SceneRenderer};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::{RenderAlphaMode, RenderWorkStats},
};

mod compact;
mod material;
mod routes;
mod wind_ids;
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn encode_surface_outputs(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        display_style: CanvasDisplayStyle,
    ) -> RenderWorkStats {
        let outputs = views.auxiliary_outputs();
        if outputs.is_empty() {
            return Default::default();
        }
        let auxiliary = targets.auxiliary.as_ref().expect("辅助附件须先获准并提交");
        let source = auxiliary.views();
        let program = &self
            .surface_outputs
            .program(outputs, source.predicted_previous_depth_source.is_some())
            .producer;
        let (mut work, load_depth) =
            self.wind_id_prepass(encoder, uploads, targets, views, display_style, program);
        if let Some(pages) = &self.surface_outputs.pages {
            if let Some(producer) = &pages.producer {
                uploads.retain_frame_resource(pages.lease.clone());
                producer.encode(encoder, &mut work);
            }
        }
        let mut attachments = vec![source.normal_source.map(clear_color)];
        if source.id_source.is_some() || source.motion_source.is_some() {
            attachments.push(source.id_source.map(clear_color));
        }
        if source.motion_source.is_some() {
            attachments.push(source.motion_source.map(clear_color));
        }
        if let Some(predicted) = source.predicted_previous_depth_source {
            attachments.push(Some(clear_color(predicted)));
        }
        if let Some(memo) = auxiliary.memo() {
            attachments.extend(memo.map(|(view, _)| Some(clear_color(view))));
        }
        if let Some(views) = auxiliary.split() {
            attachments.extend(views.map(|v| Some(clear_color(v))));
        }
        if let Some(views) = auxiliary.deferred() {
            attachments.extend(views.map(|v| Some(clear_color(v))));
        }
        if !outputs.normal_roughness && !outputs.object_id && !outputs.motion_vectors {
            attachments.clear();
        }
        #[cfg(debug_assertions)]
        let mut stats = super::super::gpu_timing::raster::RasterStudy::surface(
            uploads,
            self.diagnostics.frame_index,
            self.gpu_timer.period_ns(),
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor shared screen surface producer"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: source.depth_source,
                depth_ops: Some(wgpu::Operations {
                    load: if load_depth {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(CAMERA_DEPTH_CLEAR)
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for view in views
            .views()
            .iter()
            .filter(|v| !v.auxiliary_outputs.is_empty())
        {
            super::super::post_pipeline::set_viewport(&mut pass, view.rect);
            let slot = view.output_slot as usize;
            self.light_binding(slot).retain_resources(uploads);
            pass.set_bind_group(
                0,
                self.light_binding(slot).gpu(),
                &[self.view_uniforms.offset(view.output_slot)],
            );
            self.bind_instance_attributes(&mut pass, uploads);
            if let Some(empty) = &program.empty_identity {
                pass.set_bind_group(2, empty, &[]);
            }
            if outputs.object_id && (!outputs.motion_vectors || !self.pipelines.storage_instances) {
                self.surface_identity
                    .as_ref()
                    .expect("实际身份请求须有同版目录")
                    .bind(&mut pass, uploads);
            }
            if outputs.motion_vectors {
                self.surface_outputs
                    .motion_bindings
                    .as_ref()
                    .expect("运动输入须在编码前准备")
                    .bind(&mut pass, uploads, view.output_slot);
            }
            if auxiliary.split().is_some() {
                let (group, offsets) = self.main_layer_lighting_for_view(view.output_slot, 2);
                pass.set_bind_group(4, group, offsets);
                self.retain_main_layer_lighting(view.output_slot, 2, uploads);
                work.resource_bind_calls += 1;
            }
            work.resource_bind_calls += 2;
            let style = if view.profile == RenderCanvasProfile::Game {
                CanvasDisplayStyle::Shaded
            } else {
                display_style
            };
            if view.profile == RenderCanvasProfile::Cad {
                work += self.draw_ordered_surface_outputs(
                    &mut pass,
                    uploads,
                    style,
                    program,
                    view.output_slot,
                    super::super::view_params::columns(view.raster_camera().view_projection()),
                );
            } else {
                work += self.draw_surface_output_routes(
                    &mut pass,
                    uploads,
                    style,
                    view,
                    program,
                    false,
                    #[cfg(debug_assertions)]
                    stats.as_mut(),
                );
            }
            work += self.draw_native_surface_outputs(&mut pass, uploads, program, view);
        }
        #[cfg(debug_assertions)]
        if let Some(stats) = stats {
            drop(pass);
            stats.finish(encoder);
            if let Some(buffer) = self
                .surface_outputs
                .motion_bindings
                .as_ref()
                .and_then(|b| b.counts.as_ref())
            {
                super::wind_counts::read(
                    uploads.statistics_device(),
                    encoder,
                    buffer,
                    self.diagnostics.frame_index + 1,
                );
            }
        }
        work
    }
}
pub(super) fn eligible(batch: &super::super::mesh::SceneBatch, style: CanvasDisplayStyle) -> bool {
    batch.primitive.is_surface()
        && batch.draw_domain == super::super::mesh::SceneDrawDomain::Scene
        && batch.material.surface.alpha_mode != RenderAlphaMode::Blend
        && (style != CanvasDisplayStyle::Wireframe || batch.always_shaded)
}
pub(super) fn clear_color(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    attachment(view, wgpu::Color::TRANSPARENT)
}
pub(super) fn attachment(
    view: &wgpu::TextureView,
    clear: wgpu::Color,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear),
            store: wgpu::StoreOp::Store,
        },
        depth_slice: None,
    }
}
