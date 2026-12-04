//! 原上传日志内完整热参数和实际独立Compute；取消沿原日志恢复旧同owner。
use super::super::instance_buffers::InstanceBuffers;
use super::state::LocalShadowState;
use crate::{
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::RenderWorkStats,
};
impl LocalShadowState {
    pub(in crate::canvas_wgpu::scene) fn write_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) {
        if !self.active {
            return;
        }
        let owner = self.owner.as_ref().expect("获准局部array");
        for lease in &owner.leases[1..] {
            uploads.retain_resource(lease.clone());
        }
        for view in views.views() {
            let lookup = self.geometry.lookup(view.output_slot);
            uploads.write(
                encoder,
                &owner.lookup,
                u64::from(view.output_slot) * owner.lookup_stride,
                bytemuck::bytes_of(&lookup),
            );
        }
        for (face, params) in self.geometry.faces.iter().enumerate() {
            uploads.write(
                encoder,
                &owner.raster,
                face as u64 * owner.raster_stride,
                bytemuck::bytes_of(params),
            );
        }
        if let Some(casters) = &self.casters {
            casters.write_params(encoder, uploads, &self.geometry.caster_routes());
        }
    }
    pub(in crate::canvas_wgpu::scene) fn encode_selection(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        instances: &InstanceBuffers,
    ) -> RenderWorkStats {
        if !self.active {
            return Default::default();
        }
        self.casters
            .as_ref()
            .map_or_else(RenderWorkStats::default, |c| {
                c.encode(
                    device,
                    encoder,
                    uploads,
                    instances,
                    &self.geometry.caster_routes(),
                )
            })
    }
}
