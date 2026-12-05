//! 天空无限远射线只使用同版projection/姿态，不把世界平移数值带入逆矩阵。
use super::ViewCamera;
use rcmg_core::Mat4;
use rcmg_game::Vec3;

impl ViewCamera {
    pub(in crate::canvas_wgpu) fn sky_inverse_ray_projection(self) -> Mat4 {
        let rotation_view = Mat4::look_at_rh(Vec3::ZERO, self.forward, self.up);
        (self.projection * rotation_view).inverse()
    }
}

#[cfg(test)]
mod tests;
