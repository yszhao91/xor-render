//! 两次真实全屏draw；从原Surface生产者结果读取，不重放自己的可见集。
use super::super::{
    post_pipeline,
    targets::{AttachmentRole, FrameTargets},
};
use super::{frame::active, params::ScreenAoParams, ScreenAoState};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::{ProductionRendererConfig, RenderWorkStats},
};
impl ScreenAoState {
    /// 原上传日志保留相机参数；真正取消沿原Replay/AuthoritativeRebuild恢复。
    pub(in crate::canvas_wgpu) fn write_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        config: ProductionRendererConfig,
        views: &FrameViewsPlan,
    ) {
        if !active(config, views) {
            return;
        }
        let uniform = self.uniform.as_ref().expect("SSAO参数已预付");
        uploads.retain_resource(uniform.lease.clone());
        for view in views
            .views()
            .iter()
            .filter(|v| v.profile != RenderCanvasProfile::Cad)
        {
            let params = ScreenAoParams::new(view, config.screen_ao_settings);
            uploads.write(
                encoder,
                &uniform.buffer,
                u64::from(view.output_slot) * u64::from(uniform.stride),
                bytemuck::bytes_of(&params),
            );
        }
    }
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        filter: bool,
    ) -> RenderWorkStats {
        if !targets.screen_ao_enabled() {
            return Default::default();
        }
        let bindings = self.bindings.as_ref().expect("SSAO真实配对BG已经建立");
        let program = self.program.as_ref().expect("SSAO实际PSO已准备");
        let stride = self.uniform.as_ref().unwrap().stride;
        let role = if filter {
            AttachmentRole::ScreenAoFiltered
        } else {
            AttachmentRole::ScreenAoRaw
        };
        let output = targets.screen_ao_allocation(role).unwrap();
        bindings.retain(uploads);
        if filter {
            if let (Some(tile), Some(group), [view]) =
                (&program.tile, &bindings.tile, views.views())
            {
                let tex = output.texture();
                if [view.rect.width, view.rect.height] == [tex.width(), tex.height()] {
                    let (scratch, _) = self.uniform.as_ref().unwrap().scratch.as_ref().unwrap();
                    return tile.encode(encoder, group, view.output_slot * stride, scratch, tex);
                }
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(if filter {
                "Xor SSAO bilateral"
            } else {
                "Xor SSAO gather"
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output.view(),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(if filter {
            &program.filter
        } else {
            &program.gather
        });
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            ..Default::default()
        };
        for view in views
            .views()
            .iter()
            .filter(|v| v.profile != RenderCanvasProfile::Cad)
        {
            post_pipeline::set_viewport(&mut pass, view.rect);
            pass.set_bind_group(
                0,
                if filter {
                    &bindings.filter
                } else {
                    &bindings.gather
                },
                &[view.output_slot * stride],
            );
            pass.draw(0..3, 0..1);
            work.resource_bind_calls += 1;
            work.fullscreen();
        }
        work
    }
}
