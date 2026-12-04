//! 64B局部灯行；沿用既有衰减单位，不冒充物理光度标定。
use crate::canvas_scene::{CanvasLightKind, CanvasSceneSnapshot};
use crate::canvas_wgpu::CanvasRenderError;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct LocalLight {
    pub position_range: [f32; 4],
    pub direction_cone: [f32; 4],
    pub radiance_kind: [f32; 4],
    /// 整数照明／投射资格；局部灯投射仅保存作者数据，尚无实际局部Shadow。
    pub layer_masks: [u32; 4],
}

pub(in crate::canvas_wgpu::scene) fn local_lights(
    scene: &CanvasSceneSnapshot,
) -> Result<Vec<LocalLight>, CanvasRenderError> {
    let mut result = Vec::new();
    for light in &scene.lights {
        if !light.enabled {
            continue;
        }
        crate::canvas_scene::light_validation::validate_light_fields(light)
            .map_err(|reason| CanvasRenderError::InvalidSceneLight { reason })?;
        if light.intensity <= 0.0 {
            continue;
        }
        if light.kind == CanvasLightKind::Directional {
            continue;
        }
        if result.len() == 4096 {
            return Err(CanvasRenderError::InvalidSceneLight {
                reason: "当前局部灯上限4096，拒绝静默截断",
            });
        }
        let length = light
            .direction
            .iter()
            .map(|v| f64::from(*v).powi(2))
            .sum::<f64>()
            .sqrt();
        let direction = if length <= f64::from(f32::EPSILON) {
            [0.0, -1.0, 0.0]
        } else {
            light.direction.map(|v| (f64::from(v) / length) as f32)
        };
        let energy = (light.intensity / 1000.0).clamp(0.0, 16.0);
        result.push(LocalLight {
            position_range: [
                light.position[0],
                light.position[1],
                light.position[2],
                light.range.max(0.01),
            ],
            direction_cone: [
                direction[0],
                direction[1],
                direction[2],
                light
                    .spot_outer_angle_degrees
                    .clamp(1.0, 89.0)
                    .to_radians()
                    .cos(),
            ],
            radiance_kind: [
                light.color[0] * energy,
                light.color[1] * energy,
                light.color[2] * energy,
                if light.kind == CanvasLightKind::Spot {
                    2.0
                } else {
                    1.0
                },
            ],
            layer_masks: [
                light.illumination_mask.bits(),
                light.shadow_caster_mask.bits(),
                0,
                0,
            ],
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_scene::CanvasSceneLight;
    #[test]
    fn retains_fifth_light_and_rejects_non_finite_or_excess_input() {
        assert_eq!(std::mem::size_of::<LocalLight>(), 64);
        let mut scene = CanvasSceneSnapshot {
            lights: (0..5)
                .map(|i| CanvasSceneLight::new(i.to_string(), CanvasLightKind::Point))
                .collect(),
            ..Default::default()
        };
        scene.lights[4].color = [0.25, 0.5, 0.75];
        assert_eq!(
            local_lights(&scene).unwrap()[4].radiance_kind,
            [0.25, 0.5, 0.75, 1.0]
        );
        scene.lights[0].intensity = f32::NAN;
        assert!(local_lights(&scene).is_err());
        scene.lights[0].enabled = false;
        assert_eq!(local_lights(&scene).unwrap().len(), 4);
        scene.lights = (0..4097)
            .map(|i| CanvasSceneLight::new(i.to_string(), CanvasLightKind::Point))
            .collect();
        assert!(local_lights(&scene).is_err());
    }
}
