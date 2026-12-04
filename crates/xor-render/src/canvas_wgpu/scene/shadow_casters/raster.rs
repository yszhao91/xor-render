//! root实际Shadow pass借用此PSO与专用Args；每bin仍绑定E48实际VB/IB页。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploads;

impl GpuShadowCasters {
    pub(in crate::canvas_wgpu::scene) fn shadow_pipeline(
        &self,
        masked: bool,
        double_sided: bool,
        mirrored: bool,
    ) -> &wgpu::RenderPipeline {
        self.program.shadows[usize::from(masked)].get(double_sided, mirrored)
    }

    pub(in crate::canvas_wgpu::scene) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        key: super::super::shadow_cascades::ShadowSliceKey,
        bin: usize,
        uploads: &mut FrameUploads<'_>,
    ) {
        self.draw_range(pass, key, bin as u32..bin as u32 + 1, uploads);
    }

    /// 原同版Args每项20B；全局first_instance模式才可共享G3零base发连续MDI。
    pub(in crate::canvas_wgpu::scene) fn draw_range(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        key: super::super::shadow_cascades::ShadowSliceKey,
        bins: std::ops::Range<u32>,
        uploads: &mut FrameUploads<'_>,
    ) {
        let family = self.route_slot(key);
        assert!(
            bins.start < bins.end && bins.end <= self.bins,
            "只能消费获准family/physical bin范围"
        );
        let count = bins.end - bins.start;
        assert!(
            count == 1 || self.mode.global_first_instance(),
            "多绘制须使用获准全局实例地址"
        );
        for index in [VISIBLE, ARGS, BASES] {
            uploads.retain_frame_resource(self.leases[index].clone());
        }
        let slot = u64::from(family) * u64::from(self.bins) + u64::from(bins.start);
        pass.set_bind_group(
            3,
            &self.draw_bindings,
            &[self.mode.base_offset(slot, self.stride)],
        );
        let arg_slot = u64::from(family) * u64::from(self.bins) * 2 + u64::from(bins.start);
        if count == 1 {
            pass.draw_indexed_indirect(&self.buffers[ARGS], arg_slot * 20);
        } else {
            pass.multi_draw_indexed_indirect(&self.buffers[ARGS], arg_slot * 20, count);
        }
    }
}
