//! 只有真实可见的门窗参与听者透过率；区域形体独立于开口声学。
use super::CanvasWeatherShelter;
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct CanvasWeatherExposure {
    pub global: f32,
    /// 世界水平四方向 +X,-X,+Z,-Z。
    pub directional: [f32; 4],
}
impl Default for CanvasWeatherExposure {
    fn default() -> Self {
        Self {
            global: 1.,
            directional: [1.; 4],
        }
    }
}
impl CanvasWeatherShelter {
    /// 调用者用实际场景射线回答从听者到门窗中心是否无遮挡；室外无需任何射线。
    pub fn listener_exposure_at(
        &self,
        world_m: [f64; 3],
        mut visible_to_portal: impl FnMut([f64; 3], [f64; 3], &str) -> bool,
    ) -> CanvasWeatherExposure {
        let mut local = 1.0_f32;
        self.index.visit(world_m, |index| {
            if let Some(v) = self.volumes.get(index).filter(|v| v.affects_listener) {
                local *= v.exposure_at(world_m, v.exposure);
            }
            local > 0.
        });
        if local >= 1. {
            return CanvasWeatherExposure::default();
        }
        let mut open = CanvasWeatherExposure {
            global: local,
            directional: [local; 4],
        };
        self.index.visit(world_m, |index| {
            let Some(p) = index
                .checked_sub(self.volumes.len())
                .and_then(|i| self.portals.get(i))
            else {
                return true;
            };
            let d: [f64; 3] = std::array::from_fn(|i| p.center_m[i] - world_m[i]);
            let distance = d.iter().map(|c| c * c).sum::<f64>().sqrt();
            if distance >= f64::from(p.range_m) || !visible_to_portal(world_m, p.center_m, &p.id) {
                return true;
            }
            let influence =
                (1. - (distance / f64::from(p.range_m)) as f32).powf(p.falloff_exponent);
            let mut direction = if distance > 0. {
                d.map(|c| (c / distance) as f32)
            } else {
                [0.; 3]
            };
            if (0..3)
                .map(|i| direction[i] * p.forward_world[i])
                .sum::<f32>()
                > 0.
            {
                direction = p.forward_world.map(|v| -v);
            }
            // 原门窗方向权重将竖轴减半再归一化；向上的天气暴露不由水平门窗提高。
            direction[1] *= 0.5;
            let length = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
            let [x, _, z] = if length > 0. {
                direction.map(|v| v / length)
            } else {
                [0.; 3]
            };
            open.global = (open.global + influence * p.global).min(1.);
            for (level, lobe) in open.directional.iter_mut().zip([x, -x, z, -z]) {
                *level = (*level + influence * p.directional * lobe.max(0.)).min(1.);
            }
            true
        });
        open
    }
}
