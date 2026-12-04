//! 原像素上下文的临时单位适配；不拥有相机、作者、几何或选择历史。
use super::*;
use crate::canvas_scene::CanvasPixelQueryContext;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) enum PointerGeometry<'a> {
    /// 旧无viewport/DPI入口保持原归一化语义，不能冒充精确像素入口。
    Legacy(f32),
    /// 整个输入批次只借同次原上下文的真实单位。
    Pixels(&'a CanvasPixelQueryContext),
}
impl PointerGeometry<'_> {
    pub(super) fn aspect(self) -> f32 {
        match self {
            Self::Legacy(aspect) => aspect,
            Self::Pixels(p) => p.rect().width as f32 / p.rect().height as f32,
        }
    }
    pub(super) fn radius(self, legacy: f32) -> f32 {
        match self {
            Self::Legacy(_) => legacy,
            Self::Pixels(p) => p.physical_radius() / p.rect().height as f32,
        }
    }
    pub(super) fn adjacent(self, pointer: [f32; 2]) -> [f32; 2] {
        let delta = match self {
            Self::Legacy(aspect) => 0.012 / aspect.max(1e-6),
            Self::Pixels(p) => p.physical_radius() / p.rect().width as f32,
        };
        [pointer[0] + delta, pointer[1]]
    }
    pub(super) fn dragged(self, start: [f32; 2], end: [f32; 2], preview: bool) -> bool {
        let delta = [end[0] - start[0], end[1] - start[1]];
        match self {
            Self::Legacy(aspect) => {
                (delta[0] * if preview { aspect } else { 1. }).hypot(delta[1])
                    >= POINTER_DRAG_THRESHOLD
            }
            Self::Pixels(p) => {
                // 4逻辑px是手势启动距离，独立于6px选择孔径和作者长度容差。
                (delta[0] * p.rect().width as f32).hypot(delta[1] * p.rect().height as f32)
                    >= 4. * p.scale_factor()
            }
        }
    }
    /// 已判定拖框后，查询的窄轴至少覆盖一个真实物理像素；不改变4DIP手势门。
    /// 只扩不足一像素的轴，在视口边界向内挪带；普通轴及旧无像素入口保原值。
    pub(super) fn selection_corners(self, mut start: [f32; 2], mut end: [f32; 2]) -> [[f32; 2]; 4] {
        if let Self::Pixels(pixels) = self {
            for (axis, extent) in [pixels.rect().width, pixels.rect().height]
                .into_iter()
                .enumerate()
            {
                let a = f64::from(start[axis]);
                let b = f64::from(end[axis]);
                let minimum = 1. / f64::from(extent);
                if (b - a).abs() >= minimum {
                    continue;
                }
                let center = (a * 0.5 + b * 0.5).clamp(0., 1.);
                let low = (center - minimum * 0.5).clamp(0., 1. - minimum);
                let high = (low + minimum).min(1.);
                // 查询坐标仍为原f32归一化值；向外舍入避免RN使一物理像素带再次缩窄。
                let mut lo = low as f32;
                let mut hi = high as f32;
                if f64::from(lo) > low {
                    lo = lo.next_down();
                }
                if f64::from(hi) < high {
                    hi = hi.next_up();
                }
                (start[axis], end[axis]) = if a <= b { (lo, hi) } else { (hi, lo) };
            }
        }
        [start, [end[0], start[1]], end, [start[0], end[1]]]
    }
    pub(super) fn attach(
        self,
        camera: impl InteractionCamera,
        inputs: &[CanvasPointerInput],
        outcome: &mut CanvasInputOutcome,
    ) {
        let Self::Pixels(pixels) = self else { return };
        let Some(expected) = outcome.selection_ray else {
            return;
        };
        for input in inputs.iter().rev() {
            let pointer = [input.normalized_x, input.normalized_y];
            let Ok(context) = pixels.at_pointer(pointer) else {
                continue;
            };
            let (ray, maximum_distance) = camera.ray_segment(pointer, self.aspect());
            let actual = CanvasSelectionRay {
                origin: [ray.origin.x, ray.origin.y, ray.origin.z],
                direction: [ray.direction.x, ray.direction.y, ray.direction.z],
                maximum_distance,
            };
            if actual == expected {
                outcome.pointer_pixel_context = Some(context);
                break;
            }
        }
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod marquee_tests;
