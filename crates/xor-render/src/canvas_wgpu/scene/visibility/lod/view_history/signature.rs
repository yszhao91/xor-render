//! 历史身份使用作者投影及实际有效extent；不拿输出slot或矩阵hash当相机身份。
use super::state::ViewSignature;
use crate::{canvas_scene::CanvasProjection, canvas_wgpu::views::FrameView};

pub(super) fn of(view: &FrameView) -> ViewSignature {
    let projection = match view.camera.scene_camera().projection {
        CanvasProjection::Perspective {
            vertical_fov_degrees,
            near,
            far,
        } => [
            0,
            vertical_fov_degrees.to_bits(),
            near.to_bits(),
            far.to_bits(),
        ],
        CanvasProjection::Orthographic {
            vertical_size,
            near,
            far,
        } => [1, vertical_size.to_bits(), near.to_bits(), far.to_bits()],
    };
    ViewSignature {
        projection,
        extent: [view.rect.width, view.rect.height],
        projection_extent: view.camera.projection_extent(),
        cut_revision: view.cut_revision,
        inherited_camera: view.inherited_camera,
        interactions: view.editor_interaction(),
        visibility_distance: view
            .visibility_distance
            .max_distance()
            .map_or(0, f32::to_bits),
    }
}
