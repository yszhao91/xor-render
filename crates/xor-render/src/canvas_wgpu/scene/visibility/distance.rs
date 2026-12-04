//! 距离政策到现有scan保留lane的唯一ABI桥；不增加buffer、binding或逐对象CPU工作。
use crate::{canvas::CanvasVisibilityDistance, canvas_wgpu::views::FrameView};

#[cfg(test)]
mod tests;

/// x/y/z仍完全归扫描寻址；整数w承载bitcast的eye xyz和max distance。
/// 关闭时清四lane，不能继承前一个视图或前一帧的距离政策。
pub(in crate::canvas_wgpu::scene) fn write_lanes(
    levels: &mut [[u32; 4]; 6],
    eye: [f32; 3],
    policy: CanvasVisibilityDistance,
) {
    let values = match policy.max_distance() {
        Some(maximum) => [eye[0], eye[1], eye[2], maximum],
        None => [0.0; 4],
    };
    for (level, value) in levels[2..].iter_mut().zip(values) {
        level[3] = value.to_bits();
    }
}

pub(in crate::canvas_wgpu::scene) fn write_view_lanes(levels: &mut [[u32; 4]; 6], view: FrameView) {
    let eye = view.camera.eye();
    write_lanes(levels, [eye.x, eye.y, eye.z], view.visibility_distance);
}

impl super::super::SceneRenderer {
    /// 在任何回收、预算预留或Copy之前拒绝没有实际GPU执行路线的显式政策。
    pub(in crate::canvas_wgpu) fn validate_visibility_distance(
        &self,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        if self.visibility.is_some() || self.lod_enabled {
            return Ok(());
        }
        for (request, view) in views.requests().iter().zip(views.views()) {
            if !view.visibility_distance.is_disabled() {
                return Err(crate::canvas_wgpu::views::invalid(
                    &request.id,
                    "距离筛选要求实际启用的GPU可见性路径",
                ));
            }
        }
        Ok(())
    }
}
