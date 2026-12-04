//! 正交导航尺度只由原有限投影的可表示性准入；不设置世界单位下限。
use super::*;
use crate::canvas::author_camera::projection::projection;
use crate::canvas::author_camera::{finite_matrix, validate_inverse_rays};

impl OrbitCamera {
    pub(super) fn zoom_orthographic(
        &mut self,
        factor: f32,
        anchor: (f32, f32),
        aspect: f32,
    ) -> bool {
        let Some(size) = self.orthographic_size else {
            return false;
        };
        if !factor.is_finite()
            || factor <= 0.
            || ![anchor.0, anchor.1].into_iter().all(f32::is_finite)
        {
            return false;
        }
        let next = (f64::from(size) * f64::from(factor)) as f32;
        if next.to_bits() == size.to_bits() {
            return false;
        }
        let mut candidate = *self;
        candidate.orthographic_size = Some(next);
        // 先验证候选再解射线；拒绝不能把NaN或退化逆矩阵写进当前导航相机。
        if !candidate.valid_orthographic_scale(aspect) {
            return false;
        }
        let (Some(before), Some(after)) = (
            self.zoom_anchor(anchor, aspect),
            candidate.zoom_anchor(anchor, aspect),
        ) else {
            return false;
        };
        candidate.target += before - after;
        if !candidate.valid_orthographic_scale(aspect) {
            return false;
        }
        *self = candidate;
        true
    }

    fn valid_orthographic_scale(self, aspect: f32) -> bool {
        let Some(vertical_size) = self.orthographic_size else {
            return false;
        };
        let source = CanvasProjection::Orthographic {
            vertical_size,
            near: self.near,
            far: self.far,
        };
        if projection(source, aspect).is_err() {
            return false;
        }
        let vp = self.view_projection(aspect);
        let inverse = vp.inverse();
        if !finite_matrix(vp) || !finite_matrix(inverse) || validate_inverse_rays(inverse).is_err()
        {
            return false;
        }
        // 固定五个NDC样点的往返预算是无量纲f32误差，不是世界尺寸或吸附容差。
        // 它明确拒绝大平移下已坍缩的正交XY；不宣称整个视口/任意坐标的像素证明。
        for [x, y] in [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.], [0., 0.]] {
            let world = inverse * Vec4::new(x, y, 0.5, 1.);
            let world = world / world.w;
            let clip = vp * world;
            let actual = clip / clip.w;
            if !actual.to_array().into_iter().all(f32::is_finite)
                || (actual.x - x).abs() > 64. * f32::EPSILON
                || (actual.y - y).abs() > 64. * f32::EPSILON
            {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
