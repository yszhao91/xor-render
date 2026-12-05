//! Canvas 场景灯光快照到紧凑 GPU 参数的转换。

use crate::canvas_scene::{CanvasLightKind, CanvasSceneSnapshot};
use xor_math::{Mat4, Vec3};
mod directional_presence;
mod shadow_projection;
use shadow_projection::shadow_matrix;

// 仅是兼容Uniform的容量；超过四灯由独立灯表/Forward+路径消费，不在此处宣称全量。
const MAX_LOCAL_LIGHTS: usize = 4;

#[derive(Debug, Clone, Copy)]
pub(super) struct SceneLighting {
    pub(super) directional_direction: [f32; 4],
    pub(super) directional_radiance: [f32; 4],
    pub(super) directional_illumination_mask: u32,
    pub(super) directional_shadow_caster_mask: u32,
    pub(super) local_positions_range: [[f32; 4]; MAX_LOCAL_LIGHTS],
    pub(super) local_directions_cone: [[f32; 4]; MAX_LOCAL_LIGHTS],
    pub(super) local_radiance_kind: [[f32; 4]; MAX_LOCAL_LIGHTS],
    pub(super) local_illumination_masks: [u32; MAX_LOCAL_LIGHTS],
    pub(super) local_count: u32,
    pub(super) light_view_projection: Mat4,
    directional_headlight: bool,
    shadow_bounds: Option<super::bounds::SceneAabb>,
}

impl Default for SceneLighting {
    fn default() -> Self {
        Self {
            directional_direction: [-0.42, -0.82, -0.36, 0.0],
            directional_radiance: [1.0, 0.98, 0.92, 0.0],
            directional_illumination_mask: u32::MAX,
            directional_shadow_caster_mask: u32::MAX,
            local_positions_range: [[0.0; 4]; MAX_LOCAL_LIGHTS],
            local_directions_cone: [[0.0; 4]; MAX_LOCAL_LIGHTS],
            local_radiance_kind: [[0.0; 4]; MAX_LOCAL_LIGHTS],
            local_illumination_masks: [u32::MAX; MAX_LOCAL_LIGHTS],
            local_count: 0,
            light_view_projection: Mat4::IDENTITY,
            directional_headlight: false,
            shadow_bounds: None,
        }
    }
}

impl SceneLighting {
    /// CSM只取同版世界方向；投影由获准的future-root分段计划唯一计算。
    pub(super) fn resolved_view_direction(
        self,
        camera: crate::canvas_wgpu::views::ViewCamera,
    ) -> [f32; 3] {
        let direction = Vec3::new(
            self.directional_direction[0],
            self.directional_direction[1],
            self.directional_direction[2],
        );
        let world = if self.directional_headlight {
            camera.view_relative_direction(direction)
        } else {
            direction
        };
        [world.x, world.y, world.z]
    }
    /// 仅相机主光重算方向/阴影矩阵；复用已提交的增量世界包围盒，不逐帧扫描顶点。
    #[cfg(test)]
    pub(super) fn resolved_directional(
        self,
        camera: crate::canvas_wgpu::camera::OrbitCamera,
    ) -> ([f32; 4], Mat4) {
        self.directional_for_world(camera.view_relative_direction(Vec3::new(
            self.directional_direction[0],
            self.directional_direction[1],
            self.directional_direction[2],
        )))
    }

    /// 独立视图只对相机主光求世界方向；沿已提交root bounds做常数规模投影。
    pub(super) fn resolved_view_directional(
        self,
        camera: crate::canvas_wgpu::views::ViewCamera,
    ) -> ([f32; 4], Mat4) {
        self.directional_for_world(camera.view_relative_direction(Vec3::new(
            self.directional_direction[0],
            self.directional_direction[1],
            self.directional_direction[2],
        )))
    }

    fn directional_for_world(self, world: Vec3) -> ([f32; 4], Mat4) {
        if !self.directional_headlight {
            return (self.directional_direction, self.light_view_projection);
        }
        let direction = [world.x, world.y, world.z];
        (
            [direction[0], direction[1], direction[2], 0.0],
            shadow_matrix(self.shadow_bounds, direction),
        )
    }

    pub(super) fn from_snapshot(
        scene: &CanvasSceneSnapshot,
        bounds: Option<super::bounds::SceneAabb>,
    ) -> Self {
        let enabled = scene
            .lights
            .iter()
            .filter(|light| light.enabled && light.intensity > 0.0)
            .collect::<Vec<_>>();
        if enabled.is_empty() {
            // 默认主光也必须覆盖权威场景边界，单位矩阵会裁掉原点范围以外的遮挡体。
            let fallback = Self::default();
            return Self {
                shadow_bounds: bounds,
                directional_radiance: if scene.lights.is_empty() {
                    fallback.directional_radiance
                } else {
                    [0.0; 4]
                },
                light_view_projection: shadow_matrix(
                    bounds,
                    [
                        fallback.directional_direction[0],
                        fallback.directional_direction[1],
                        fallback.directional_direction[2],
                    ],
                ),
                ..fallback
            };
        }

        let mut result = Self {
            directional_direction: [0.0, -1.0, 0.0, 0.0],
            directional_radiance: [0.0; 4],
            shadow_bounds: bounds,
            ..Self::default()
        };
        if let Some(light) = Self::selected_directional(scene) {
            let direction = normalize(light.direction);
            result.directional_headlight = light.headlight;
            result.directional_illumination_mask = light.illumination_mask.bits();
            result.directional_shadow_caster_mask = light.shadow_caster_mask.bits();
            result.directional_direction = [direction[0], direction[1], direction[2], 0.0];
            result.directional_radiance = Self::directional_radiance(light);
        }

        for (index, light) in enabled
            .into_iter()
            .filter(|light| light.kind != CanvasLightKind::Directional)
            .take(MAX_LOCAL_LIGHTS)
            .enumerate()
        {
            let direction = normalize(light.direction);
            let energy = (light.intensity / 1_000.0).clamp(0.0, 16.0);
            let kind = if light.kind == CanvasLightKind::Spot {
                2.0
            } else {
                1.0
            };
            result.local_positions_range[index] = [
                light.position[0],
                light.position[1],
                light.position[2],
                light.range.max(0.01),
            ];
            result.local_directions_cone[index] = [
                direction[0],
                direction[1],
                direction[2],
                light
                    .spot_outer_angle_degrees
                    .clamp(1.0, 89.0)
                    .to_radians()
                    .cos(),
            ];
            result.local_radiance_kind[index] = [
                light.color[0].max(0.0) * energy,
                light.color[1].max(0.0) * energy,
                light.color[2].max(0.0) * energy,
                kind,
            ];
            result.local_illumination_masks[index] = light.illumination_mask.bits();
            result.local_count += 1;
        }
        result.light_view_projection = shadow_matrix(
            bounds,
            [
                result.directional_direction[0],
                result.directional_direction[1],
                result.directional_direction[2],
            ],
        );
        result
    }
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = value
        .iter()
        .map(|component| component * component)
        .sum::<f32>()
        .sqrt();
    if !length.is_finite() {
        let length = value
            .iter()
            .map(|v| f64::from(*v).powi(2))
            .sum::<f64>()
            .sqrt();
        if length.is_finite() && length > f64::from(f32::EPSILON) {
            return value.map(|v| (f64::from(v) / length) as f32);
        }
        [0.0, -1.0, 0.0]
    } else if length <= f32::EPSILON {
        [0.0, -1.0, 0.0]
    } else {
        value.map(|component| component / length)
    }
}

#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod solar_tests;
#[cfg(test)]
mod tests;
