//! 相机手势遵守已验证的观察上方向；行星/倾斜作者不能被写死为全局 Y 轴。
use super::*;
use rcmg_core::Quat;

impl OrbitCamera {
    pub(super) fn rotate_navigation(&mut self, yaw_delta: f32, pitch_delta: f32) {
        let up = self.view_up.normalize_or_zero();
        let offset = (self.eye() - self.target).normalize_or_zero();
        let yaw = Quat::from_axis_angle(up, yaw_delta).mul_vec3(offset);
        let right = (-yaw).cross(up).normalize_or_zero();
        let pitch = yaw.dot(up).clamp(-1.0, 1.0).asin();
        let limit = 89.0_f32.to_radians();
        let next_pitch = (pitch + pitch_delta).clamp(-limit, limit);
        let direction = Quat::from_axis_angle(right, pitch - next_pitch)
            .mul_vec3(yaw)
            .normalize_or_zero();
        self.locked_direction = Some(direction);
        self.yaw = direction.x.atan2(direction.z);
        self.pitch = direction.y.clamp(-1.0, 1.0).asin();
    }

    /// 旧局部视口保留原范围；已经准入的行星视距不能在一次滚轮输入后跳回百万单位。
    pub(super) fn navigation_distance_limit(self) -> f32 {
        self.far.max(self.distance).max(1_000_000.0)
    }
}
