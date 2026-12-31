//! 方位标消耗自己的左键手势，不触发场景选取或修改作者相机。
use super::{super::guides::compass::Compass, *};

impl SceneInteractionController {
    pub(super) fn compass_input(
        &mut self,
        camera: &mut impl NavigableCamera,
        input: &CanvasPointerInput,
        aspect: f32,
        outcome: &mut CanvasInputOutcome,
    ) -> bool {
        let height = self.guide_height.filter(|_| self.guide_compass);
        let hit = || {
            let h = height?;
            let (forward, up) = camera.guide_orientation();
            Compass::new([aspect * h, h], forward, up)?
                .hit([input.normalized_x, input.normalized_y])
        };
        let left = input.button == Some(CanvasPointerButton::Left);
        let choice = match input.phase {
            CanvasPointerPhase::Down if left => {
                self.compass_pressed = None;
                if self.active_gizmo.is_some()
                    || self.active_object_drag.is_some()
                    || self.active_selection.is_some()
                {
                    return false;
                }
                self.compass_pressed = hit();
                return self.compass_pressed.is_some();
            }
            CanvasPointerPhase::Move if self.compass_pressed.is_some() => return true,
            CanvasPointerPhase::Up if left && self.compass_pressed.is_some() => {
                let pressed = self.compass_pressed.take();
                self.suppress_next_click = true;
                hit().filter(|value| Some(*value) == pressed)
            }
            // 某些平台只合成 Click。已有 Down/Up 时沿用选择系统的去重标记。
            CanvasPointerPhase::Click
                if left
                    && !self.suppress_next_click
                    && self.active_gizmo.is_none()
                    && self.active_selection.is_none()
                    && self.active_object_drag.is_none() =>
            {
                let Some(choice) = hit() else { return false };
                Some(choice)
            }
            _ => return false,
        };
        if let Some(choice) = choice {
            let cut = camera.guide_standard_view(choice);
            outcome.camera_changed |= cut;
            self.guide_camera_cut |= cut;
        }
        true
    }
}
