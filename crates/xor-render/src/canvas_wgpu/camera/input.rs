//! 保留上游光标锚定缩放与拖动输入语义。
use super::*;
impl OrbitCamera {
    /// 坐标域切换只终止鼠标手势，保留相机 pose、投影和作者参数 bits。
    pub(in crate::canvas_wgpu) fn clear_pointer_gesture(&mut self) {
        self.active_button = None;
        self.last_pointer = None;
    }

    pub(in crate::canvas_wgpu) fn handle_input(
        &mut self,
        input: &CanvasPointerInput,
        aspect_ratio: f32,
    ) -> bool {
        let current = (input.normalized_x, input.normalized_y);
        match input.phase {
            CanvasPointerPhase::Down
                if matches!(
                    input.button,
                    Some(CanvasPointerButton::Right | CanvasPointerButton::Middle)
                ) =>
            {
                self.active_button = input.button;
                self.last_pointer = Some(current);
                false
            }
            CanvasPointerPhase::Move => self.drag_to(current, input.button),
            CanvasPointerPhase::Up
            | CanvasPointerPhase::Click
            | CanvasPointerPhase::DoubleClick => {
                self.active_button = None;
                self.last_pointer = None;
                false
            }
            CanvasPointerPhase::Wheel if input.delta_y != 0.0 => {
                if !input.delta_y.is_finite() {
                    return false;
                }
                // 合并事件仍保留完整滚动量；正反滚动使用互逆倍率。
                let factor = 0.88_f32.powf(input.delta_y.clamp(-64.0, 64.0));
                if self.orthographic_size.is_some() {
                    return self.zoom_orthographic(factor, current, aspect_ratio);
                }
                let anchor_before = self.zoom_anchor(current, aspect_ratio);
                self.distance =
                    (self.distance * factor).clamp(0.05, self.navigation_distance_limit());
                if let (Some(before), Some(after)) =
                    (anchor_before, self.zoom_anchor(current, aspect_ratio))
                {
                    self.target += before - after;
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn zoom_anchor(self, normalized: (f32, f32), aspect_ratio: f32) -> Option<Vec3> {
        let normal = (self.target - self.eye()).normalize_or_zero();
        if normal.length_squared() <= 1.0e-8 {
            return None;
        }
        let ray = self.ray([normalized.0, normalized.1], aspect_ratio);
        let denominator = ray.direction.dot(normal);
        if denominator.abs() <= 1.0e-8 {
            return None;
        }
        let distance = (self.target - ray.origin).dot(normal) / denominator;
        (distance.is_finite() && distance >= 0.0).then_some(ray.origin + ray.direction * distance)
    }

    fn drag_to(&mut self, current: (f32, f32), input_button: Option<CanvasPointerButton>) -> bool {
        let button = self.active_button.or(input_button);
        let Some(previous) = self.last_pointer else {
            if button.is_some() {
                self.last_pointer = Some(current);
            }
            return false;
        };
        let delta = (current.0 - previous.0, current.1 - previous.1);
        let changed = match button {
            Some(CanvasPointerButton::Right) if self.orthographic_size.is_none() => {
                self.rotate_navigation(-delta.0 * 5.2, -delta.1 * 3.8);
                true
            }
            Some(CanvasPointerButton::Middle) => {
                let forward = (self.target - self.eye()).normalize();
                let right = forward.cross(self.view_up).normalize_or_zero();
                let up = right.cross(forward).normalize();
                let scale = self.distance * 1.15;
                self.target -= right * delta.0 * scale;
                self.target += up * delta.1 * scale;
                true
            }
            _ => false,
        };
        if button.is_some() {
            self.last_pointer = Some(current);
        }
        changed
    }
}
