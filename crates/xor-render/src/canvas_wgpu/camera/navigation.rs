//! 专业Scene手势借原Orbit相机位姿；看向保持eye，公转保持pivot，飞行按真实时间积分。
use super::*;
use crate::canvas_scene::{CanvasNavigationFrame, CanvasNavigationGesture};
impl OrbitCamera {
    pub(in crate::canvas_wgpu) fn navigate(
        &mut self,
        frame: CanvasNavigationFrame,
        extent: [u32; 2],
    ) -> bool {
        if frame.validate().is_err() || extent.contains(&0) {
            return false;
        }
        let [dx, dy] = if frame.normalized_delta {
            [
                frame.delta[0] * extent[0] as f32,
                frame.delta[1] * extent[1] as f32,
            ]
        } else {
            frame.delta
        };
        let changed =
            dx != 0. || dy != 0. || (frame.elapsed_seconds > 0. && frame.movement != [0.; 3]);
        if !changed {
            return false;
        }
        let sensitivity = 0.2_f32.to_radians();
        match frame.gesture {
            CanvasNavigationGesture::Fly if self.orthographic_size.is_none() => {
                let eye = self.eye();
                self.rotate_navigation(-dx * sensitivity, dy * sensitivity);
                self.target = eye - self.orbit_offset();
                let forward = (self.target - eye).normalize_or_zero();
                let up = self.view_up.normalize_or_zero();
                let right = forward.cross(up).normalize_or_zero();
                let movement = (right * frame.movement[0]
                    + up * frame.movement[1]
                    + forward * frame.movement[2])
                    .normalize_or_zero();
                let step = frame.speed_meters_per_second
                    * frame.elapsed_seconds
                    * if frame.boost { 4. } else { 1. };
                self.target += movement * step;
            }
            CanvasNavigationGesture::Orbit if self.orthographic_size.is_none() => {
                self.rotate_navigation(-dx * sensitivity, -dy * sensitivity);
            }
            CanvasNavigationGesture::Fly
            | CanvasNavigationGesture::Pan
            | CanvasNavigationGesture::Orbit => {
                let forward = (self.target - self.eye()).normalize_or_zero();
                let right = forward.cross(self.view_up).normalize_or_zero();
                let up = right.cross(forward).normalize_or_zero();
                // X/Y同像素世界比例：横向视场由aspect隐含于实际width/height，不再借distance常数。
                let visible_height = self
                    .orthographic_size
                    .unwrap_or(2. * self.distance * (self.fov_y_radians * 0.5).tan());
                let world_per_pixel = visible_height / extent[1] as f32;
                self.target += (-right * dx + up * dy) * world_per_pixel;
            }
            CanvasNavigationGesture::Dolly => {
                // Dolly遵循常见视口手势：仅垂直拖动改变前后距离，横向移动不意外缩放。
                let factor = (dy * 0.005).clamp(-10., 10.).exp();
                if self.orthographic_size.is_some() {
                    if factor != 1.
                        && !self.zoom_orthographic(
                            factor,
                            (0.5, 0.5),
                            extent[0] as f32 / extent[1] as f32,
                        )
                    {
                        return false;
                    }
                } else {
                    self.distance =
                        (self.distance * factor).clamp(0.05, self.navigation_distance_limit());
                }
            }
        }
        self.clear_pointer_gesture();
        true
    }
    fn orbit_offset(self) -> Vec3 {
        if let Some(direction) = self.locked_direction {
            return direction * self.distance;
        }
        let h = self.distance * self.pitch.cos();
        Vec3::new(
            h * self.yaw.sin(),
            self.distance * self.pitch.sin(),
            h * self.yaw.cos(),
        )
    }
    /// 按真实视场和aspect拟合包围球，小模型不被固定0.5米下限缩成一个像素。
    pub(in crate::canvas_wgpu) fn focus_fitted(
        &mut self,
        target: Vec3,
        radius: f32,
        aspect: f32,
    ) -> bool {
        let radius = radius.max(0.001);
        self.focus(target, radius);
        if self.orthographic_size.is_some() {
            // 原min/max对NaN回退为1；有限参数用clamp，保留未资格化legacy调用的旧回退。
            let aspect = if aspect.is_nan() {
                1.0
            } else {
                aspect.clamp(0.01, 1.0)
            };
            self.orthographic_size = Some(2.2 * radius / aspect);
        } else {
            let vertical = self.fov_y_radians * 0.5;
            let horizontal = (vertical.tan() * aspect).atan();
            self.distance = (radius / vertical.min(horizontal).sin() * 1.1).max(0.05);
        }
        self.far = self.far.max(self.distance + radius * 1.25);
        self.near = self.near.min((self.distance - radius).max(0.001) * 0.5);
        true
    }
}
