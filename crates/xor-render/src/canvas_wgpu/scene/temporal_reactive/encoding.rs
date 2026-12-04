//! 主图之后重放同源透明/工具与边线覆盖；读取真实主深度，不提交第二份主颜色。
use super::super::{post_pipeline::set_viewport, targets::FrameTargets, SceneRenderer};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn encode_temporal_reactive(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        display_style: CanvasDisplayStyle,
        precipitation: super::super::pipeline::precipitation::PrecipitationDraw,
    ) -> RenderWorkStats {
        let Some(source) = targets.reactive_views() else {
            return Default::default();
        };
        let program = self
            .temporal_reactive
            .program
            .as_ref()
            .expect("反应程序须先联合准入");
        let materials = self.materials.as_ref().expect("同版真实材质");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor actual transparent and tool reactive coverage"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: source.source,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            // 主图已有同sample深度；只测、不clear、不写，保证遮挡关系一致。
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut work = RenderWorkStats::default();
        for view in views.views().iter().filter(|v| v.temporal_aa) {
            let style = if view.profile == RenderCanvasProfile::Game {
                CanvasDisplayStyle::Shaded
            } else {
                display_style
            };
            set_viewport(&mut pass, view.rect);
            self.light_binding(view.output_slot as usize)
                .retain_resources(uploads);
            pass.set_bind_group(
                0,
                self.light_binding(view.output_slot as usize).gpu(),
                &[self.view_uniforms.offset(view.output_slot)],
            );
            self.retain_lighting_for_view(view.output_slot, uploads);
            pass.set_bind_group(
                2,
                self.lighting_bindings_for_view(view.output_slot),
                self.lighting_dynamic_offsets_for_view(view.output_slot),
            );
            self.bind_instance_attributes(&mut pass, uploads);
            work.resource_bind_calls += 2;
            work +=
                self.draw_reactive_surfaces(&mut pass, materials, uploads, style, view, program);
            work += self.draw_reactive_edges(&mut pass, materials, uploads, style, view, program);
            work += self.draw_reactive_feedback(&mut pass, materials, uploads, view, program);
            if view.profile != RenderCanvasProfile::Cad {
                work += self.draw_precipitation(&mut pass, view.output_slot, precipitation, true);
            }
        }
        work
    }
}
