//! 176B逐视图ABI；完整整数mask复用既有保留lane，不改变scan地址。
use super::GpuVisibility;
use crate::canvas::RenderCanvasProfile;
use crate::canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CullParams {
    view_projection: [[f32; 4]; 4],
    counts: [u32; 4],
    levels: [[u32; 4]; super::scan::MAX_LEVELS],
}

impl CullParams {
    fn scan_and_order(scene: &super::VisibilityScene) -> [[u32; 4]; super::scan::MAX_LEVELS] {
        let mut levels = scene.scan.levels;
        // 仅主图普通筛选使用。0 表示原有二维分派，非零时尾组数来自同目录的一维分派。
        if !scene.order_instances.is_empty() {
            levels[1][3] = scene.order_instances.start + 1;
        }
        levels
    }

    pub(super) fn for_view(
        scene: &super::VisibilityScene,
        view: crate::canvas_wgpu::views::FrameView,
    ) -> Self {
        let mut params = Self::new(
            super::super::view_params::columns(view.cull_view_projection()),
            [
                scene.candidates,
                scene.bins,
                view.output_slot,
                view.output_slot * scene.candidates,
            ],
            Self::scan_and_order(scene),
            view.cull_mask,
        );
        super::distance::write_view_lanes(&mut params.levels, view);
        params
    }

    fn new(
        matrix: [[f32; 4]; 4],
        counts: [u32; 4],
        mut levels: [[u32; 4]; 6],
        cull_mask: u32,
    ) -> Self {
        // levels的x/y/z仍由scan负责；w是未用于寻址的整数相机资格。
        levels[0][3] = cull_mask;
        Self {
            view_projection: matrix,
            counts,
            levels,
        }
    }
}

impl GpuVisibility {
    pub(in crate::canvas_wgpu::scene) fn write_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) {
        let Some(scene) = &self.scene else { return };
        assert_eq!(
            scene.index_mode, self.index_mode,
            "可见目录和PSO地址模式必须一致"
        );
        for view in views.views() {
            if view.profile == RenderCanvasProfile::Cad {
                continue;
            }
            let params = CullParams::for_view(scene, *view);
            uploads.retain_resource(self.params_lease.clone());
            uploads.write(
                encoder,
                &self.params,
                u64::from(view.output_slot) * self.uniform_stride,
                bytemuck::bytes_of(&params),
            );
        }
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_matrix(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: u32,
        matrix: [[f32; 4]; 4],
    ) {
        self.test_matrix_with_mask(encoder, uploads, view, matrix, u32::MAX);
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_matrix_with_mask(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: u32,
        matrix: [[f32; 4]; 4],
        cull_mask: u32,
    ) {
        let scene = self.scene.as_ref().unwrap();
        let params = CullParams::new(
            matrix,
            [scene.candidates, scene.bins, view, view * scene.candidates],
            CullParams::scan_and_order(scene),
            cull_mask,
        );
        uploads.retain_resource(self.params_lease.clone());
        uploads.write(
            encoder,
            &self.params,
            u64::from(view) * self.uniform_stride,
            bytemuck::bytes_of(&params),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integer_mask_preserves_scan_and176_byte_abi() {
        assert_eq!(std::mem::size_of::<CullParams>(), 176);
        assert_eq!(std::mem::offset_of!(CullParams, levels), 80);
        let levels = [[7, 11, 13, 0]; 6];
        for mask in [0, 1, 1 << 16, 1 << 31, u32::MAX] {
            let params = CullParams::new([[0.0; 4]; 4], [1, 2, 3, 4], levels, mask);
            assert_eq!(&params.levels[0][..3], &levels[0][..3]);
            assert_eq!(&params.levels[1..], &levels[1..]);
            assert_eq!(
                u32::from_le_bytes(bytemuck::bytes_of(&params)[92..96].try_into().unwrap()),
                mask
            );
        }
    }
}
