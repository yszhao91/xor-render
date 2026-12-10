//! 隔离的米制照明/后处理作者场景；只装配原Light/Material，不实现光照算法。
use xor_render::canvas_scene::{
    CanvasLightKind, CanvasSceneLight, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
    EnvironmentMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bench {
    Directional,
    Point,
    Spot,
    PointShadow,
    SpotShadow,
    Mixed,
    Bloom,
    Tonemap,
    Exposure,
}
impl Bench {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "lighting-directional" => Self::Directional,
            "lighting-point" => Self::Point,
            "lighting-spot" => Self::Spot,
            "lighting-point-shadow" => Self::PointShadow,
            "lighting-spot-shadow" => Self::SpotShadow,
            "lighting-mixed" => Self::Mixed,
            "post-bloom" => Self::Bloom,
            "post-tonemap" => Self::Tonemap,
            "post-exposure" => Self::Exposure,
            _ => return None,
        })
    }
    pub fn bind(self, scene: &mut CanvasSceneSnapshot, input: LightingInput) {
        scene.environment.mode = EnvironmentMode::Disabled;
        // 原程序体高度、材料与Y=0地面共用原SceneConfig；取消XSL覆写，便于隔离光源贡献。
        scene.objects[0].material.inline_surface.base_color = [0.55, 0.55, 0.55, 1.];
        scene.objects[0].material.inline_surface.metallic = 0.;
        scene.objects[1].material.inline_surface.base_color = [0.4, 0.42, 0.45, 1.];
        scene.objects[1].material.inline_surface.metallic = 0.65;
        scene.objects[2].scale = [5., 1., 5.];
        let mut wall = CanvasSceneObject::new("lighting-wall", CanvasSceneShape::Cube);
        wall.position = [0., 1.5, -1.6];
        wall.scale = [3., 1.5, 0.08];
        wall.material.inline_surface.base_color = [0.45, 0.45, 0.45, 1.];
        wall.material.inline_surface.roughness = 0.85;
        scene.objects.push(wall);
        if self == Self::Directional {
            scene.lights[0].enabled = input.enabled;
            return;
        }
        scene.lights.clear();
        let count = if self == Self::Mixed { 9 } else { 1 };
        for i in 0..count {
            let spot = matches!(self, Self::Spot | Self::SpotShadow)
                || (self == Self::Mixed && i % 2 == 1);
            let mut light = CanvasSceneLight::new(
                format!("bench-light-{i}"),
                if spot {
                    CanvasLightKind::Spot
                } else {
                    CanvasLightKind::Point
                },
            );
            light.position = if count == 1 {
                [-1.3, 2., 1.2]
            } else {
                [(i % 3) as f32 * 1.5 - 1.5, 1.8, (i / 3) as f32 * 1.3 - 0.8]
            };
            light.direction = [0.15, -1., -0.5];
            light.color = if count == 1 {
                [1., 0.85, 0.65]
            } else {
                [[1., 0.12, 0.04], [0.08, 1., 0.2], [0.1, 0.25, 1.]][i % 3]
            };
            light.intensity = input.intensity;
            light.range = input.range_m;
            light.spot_outer_angle_degrees = input.cone_degrees;
            light.enabled = input.enabled;
            light.local_shadow.enabled =
                input.shadows && matches!(self, Self::PointShadow | Self::SpotShadow);
            light.local_shadow.resolution = 512;
            let mut marker =
                CanvasSceneObject::new(format!("bench-marker-{i}"), CanvasSceneShape::Sphere);
            marker.position = light.position;
            marker.scale = [0.08; 3];
            marker.cast_shadows = false;
            marker.material.inline_surface.emissive_color = light.color;
            marker.material.inline_surface.emissive_strength = 8.;
            scene.objects.push(marker);
            scene.lights.push(light);
        }
        if matches!(self, Self::Bloom | Self::Tonemap | Self::Exposure) {
            scene.objects[0].material.inline_surface.emissive_color = [1., 0.1, 0.02];
            scene.objects[0].material.inline_surface.emissive_strength = 12.;
            scene.objects[1].material.inline_surface.emissive_color = [0.02, 0.2, 1.];
            scene.objects[1].material.inline_surface.emissive_strength = 6.;
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct LightingInput {
    pub intensity: f32,
    pub range_m: f32,
    pub cone_degrees: f32,
    pub enabled: bool,
    pub shadows: bool,
}
impl Default for LightingInput {
    fn default() -> Self {
        Self {
            intensity: 4000.,
            range_m: 6.,
            cone_degrees: 30.,
            enabled: true,
            shadows: true,
        }
    }
}
impl LightingInput {
    #[cfg(any(target_arch = "wasm32", test))]
    pub fn checked(values: &[f32], enabled: bool, shadows: bool) -> Result<Self, String> {
        if values.len() != 3 {
            return Err("灯参数要求强度、范围m、聚光半角度三个值".into());
        }
        for (v, (min, max)) in values.iter().zip([(0., 16000.), (0.1, 30.), (1., 89.)]) {
            if !v.is_finite() || !(min..=max).contains(v) {
                return Err("灯参数非有限或超出本例输入域".into());
            }
        }
        Ok(Self {
            intensity: values[0],
            range_m: values[1],
            cone_degrees: values[2],
            enabled,
            shadows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lights_are_isolated_typed_and_keep_shadow_switch_separate_from_energy() {
        for bench in [
            Bench::Point,
            Bench::Spot,
            Bench::PointShadow,
            Bench::SpotShadow,
            Bench::Mixed,
            Bench::Bloom,
            Bench::Tonemap,
            Bench::Exposure,
        ] {
            let mut scene = CanvasSceneSnapshot {
                objects: vec![
                    CanvasSceneObject::new("cube", CanvasSceneShape::Cube),
                    CanvasSceneObject::new("sphere", CanvasSceneShape::Sphere),
                    CanvasSceneObject::new("generated-floor", CanvasSceneShape::Plane),
                ],
                lights: vec![CanvasSceneLight::new("sun", CanvasLightKind::Directional)],
                ..Default::default()
            };
            bench.bind(&mut scene, LightingInput::default());
            assert_eq!(scene.environment.mode, EnvironmentMode::Disabled);
            assert_eq!(
                scene.lights.len(),
                if bench == Bench::Mixed { 9 } else { 1 }
            );
            assert!(
                scene
                    .lights
                    .iter()
                    .all(|l| l.kind != CanvasLightKind::Directional
                        && l.range == 6.
                        && l.intensity == 4000.)
            );
            assert!(
                scene
                    .objects
                    .iter()
                    .filter(|o| o.id.starts_with("bench-marker"))
                    .all(|o| !o.cast_shadows)
            );
            let old = scene.lights.clone();
            let mut disabled = LightingInput::default();
            disabled.shadows = false;
            scene.objects.truncate(3);
            bench.bind(&mut scene, disabled);
            for (before, after) in old.iter().zip(&scene.lights) {
                assert_eq!(before.intensity, after.intensity);
                assert!(!after.local_shadow.enabled);
            }
        }
        assert!(LightingInput::checked(&[f32::NAN, 6., 30.], true, false).is_err());
        assert!(LightingInput::checked(&[1000., 0., 30.], true, false).is_err());
    }
}
