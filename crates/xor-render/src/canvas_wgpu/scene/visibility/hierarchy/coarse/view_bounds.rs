//! 实际剔除VP的f64逆投影AABB；退化/病态/无法认证时不作CPU剔除。
use crate::canvas_wgpu::views::FrameView;
pub(super) fn bounds(view: FrameView) -> Option<[[f64; 3]; 2]> {
    crate::canvas_wgpu::views::clip_bounds::bounds(
        view.cull_view_projection(),
        [[-1., -1.], [1., 1.]],
    )
}

pub(super) fn intersects(node: super::super::SpatialNode, view: Option<[[f64; 3]; 2]>) -> bool {
    let Some(view) = view else { return true };
    if node.minimum[3] == 0.
        || !(0..3).all(|i| {
            node.minimum[i].is_finite()
                && node.maximum[i].is_finite()
                && node.minimum[i] <= node.maximum[i]
        })
    {
        return true;
    }
    (0..3).all(|i| {
        f64::from(node.minimum[i]) <= view[1][i] && f64::from(node.maximum[i]) >= view[0][i]
    })
}
