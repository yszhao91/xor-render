//! 实际nearest样本解析编码，不与producer绘制路由混在同一叶。
use super::super::{pipeline::passes::CAMERA_DEPTH_CLEAR, targets::FrameTargets, SceneRenderer};
use super::draw::{attachment, clear_color};
use crate::{
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn resolve_surface_outputs(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        let outputs = views.auxiliary_outputs();
        if outputs.is_empty() {
            return Default::default();
        }
        let auxiliary = targets.auxiliary.as_ref().expect("实际辅助附件");
        let source = auxiliary.views();
        let mut attachments = vec![source.depth_resolved.map(|view| {
            attachment(
                view,
                wgpu::Color {
                    r: f64::from(CAMERA_DEPTH_CLEAR),
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
            )
        })];
        if outputs.normal_roughness || outputs.object_id || outputs.motion_vectors {
            attachments.push(source.normal_resolved.map(clear_color));
        }
        if !auxiliary.direct_id && (outputs.object_id || outputs.motion_vectors) {
            attachments.push(source.id_resolved.map(clear_color));
        }
        if !auxiliary.direct_history {
            if outputs.motion_vectors {
                attachments.push(source.motion_resolved.map(clear_color));
            }
            if let Some(predicted) = source.predicted_previous_depth_resolved {
                attachments.push(Some(clear_color(predicted)));
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor shared nearest sample resolve"),
            color_attachments: &attachments,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let bindings = self
            .surface_outputs
            .resolve_bindings
            .as_ref()
            .expect("解析绑定须在实际附件提交后准备");
        bindings.retain(uploads);
        pass.set_pipeline(
            &self
                .surface_outputs
                .program(outputs, source.predicted_previous_depth_source.is_some())
                .resolve
                .pipeline,
        );
        pass.set_bind_group(0, &bindings.gpu, &[]);
        pass.draw(0..3, 0..1);
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            resource_bind_calls: 1,
            ..Default::default()
        };
        work.fullscreen();
        work
    }
}
