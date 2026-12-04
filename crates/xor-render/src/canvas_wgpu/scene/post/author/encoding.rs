//! 先同encoder拷贝整HDR，再只draw实际Scene/Game view；CAD及atlas空区确定直通。
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn encode_author_post(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) -> RenderWorkStats {
        let Some(b) = &self.author_post.bindings else {
            return Default::default();
        };
        uploads.retain_graphics_program(b.program.program.clone());
        for lease in [&b.source_lease, b.depth.lease(), b.output.lease()] {
            uploads.retain_frame_resource(lease.clone());
        }
        if let Some(u) = &b.uniform {
            uploads.retain_frame_resource(u.lease.clone());
        }
        let extent = wgpu::Extent3d {
            width: b.output.texture().width(),
            height: b.output.texture().height(),
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &b.source,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: b.output.texture(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            extent,
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor author Scene HDR post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: b.output.view(),
                resolve_target: None,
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
        pass.set_pipeline(&b.program.program.owner.pipeline);
        let mut work = RenderWorkStats {
            texture_copy_commands: 1,
            // 8WH是搬运payload；理论显存读+写16WH不当成实测带宽。
            texture_copy_bytes: b.output.lease().bytes(),
            pipeline_bind_calls: 1,
            ..Default::default()
        };
        for view in views.views().iter().filter(|v| {
            matches!(
                v.profile,
                RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game
            )
        }) {
            super::super::super::post_pipeline::set_viewport(&mut pass, view.rect);
            if !b.program.program.owner.layouts.is_empty() {
                let group = &b
                    .groups
                    .iter()
                    .find(|(slot, _)| {
                        *slot
                            == if b.uniform.is_some() {
                                view.output_slot
                            } else {
                                0
                            }
                    })
                    .expect("同次已获准view有匹配BG")
                    .1;
                pass.set_bind_group(0, group, &[]);
                work.resource_bind_calls += 1;
            }
            pass.draw(0..3, 0..1);
            work.fullscreen();
        }
        work
    }
}
