//! 静态GI只哈希作者照明；天气采样、云风、动态主灯和闪电可以随宿主时间改变。
use crate::canvas_scene::{
    CanvasHeightFog, CanvasLightKind, CanvasSceneEnvironment, CanvasSceneLight,
    CanvasSceneSnapshot, EnvironmentMode,
};
use crate::production::EnvironmentAssetKey;

/// 字段次序及可选字段的序列化同原环境。无天气项目的历史proof保持原始字节。
#[derive(PartialEq, serde::Serialize)]
pub(super) struct StaticEnvironment<'a> {
    mode: EnvironmentMode,
    asset_key: Option<&'a EnvironmentAssetKey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    post_process_material: Option<&'a str>,
    rotation_xyzw: [f32; 4],
    intensity: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    fog: Option<&'a CanvasHeightFog>,
}
impl CanvasSceneEnvironment {
    pub(super) fn static_environment(&self) -> StaticEnvironment<'_> {
        let (intensity, fog) = self
            .weather
            .as_ref()
            .map_or((self.intensity, self.fog.as_ref()), |w| {
                (w.ambient_intensity, w.base_fog.as_ref())
            });
        StaticEnvironment {
            mode: self.mode,
            asset_key: self.asset_key.as_ref(),
            post_process_material: self.post_process_material.as_deref(),
            rotation_xyzw: self.rotation_xyzw,
            intensity,
            fog,
        }
    }
    fn dynamic_light_binding(&self) -> Option<(usize, &str)> {
        let s = self.weather.as_ref()?.sun.as_ref()?;
        Some((s.slot, s.light_id.as_str()))
    }
    pub(super) fn is_weather_light<C>(&self, index: usize, l: &CanvasSceneLight<C>) -> bool {
        l.kind == CanvasLightKind::Directional
            && self.dynamic_light_binding() == Some((index, l.id.as_str()))
    }
    #[cfg(any(test, feature = "wgpu-backend"))]
    pub(crate) fn same_baked_environment(&self, other: &Self) -> bool {
        self.static_environment() == other.static_environment()
            && self.dynamic_light_binding() == other.dynamic_light_binding()
    }
}
impl<C: PartialEq> CanvasSceneSnapshot<C> {
    #[cfg(any(test, feature = "wgpu-backend"))]
    pub(crate) fn same_baked_lighting(&self, other: &Self) -> bool {
        self.environment.same_baked_environment(&other.environment)
            && self.lights.len() == other.lights.len()
            && self
                .lights
                .iter()
                .zip(&other.lights)
                .enumerate()
                .all(|(i, (a, b))| {
                    a == b
                        || (self.environment.is_weather_light(i, a)
                            && other.environment.is_weather_light(i, b))
                })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dynamic_weather_keeps_static_receipt_and_original_encoding() {
        let environment = CanvasSceneEnvironment::default();
        assert_eq!(
            serde_json::to_vec(&environment.static_environment()).unwrap(),
            serde_json::to_vec(&environment).unwrap()
        );
        let mut a = CanvasSceneSnapshot::<f32>::default();
        let assets = crate::production::RenderAssetSnapshot::default();
        let initial = super::super::capture_lightmap_bake_source(&a, &assets).unwrap();
        a.environment.atmosphere = Some(crate::canvas_scene::CanvasAtmosphere {
            lightning_flash: 0.8,
            ..Default::default()
        });
        assert_eq!(
            initial.proof,
            super::super::capture_lightmap_bake_source(&a, &assets)
                .unwrap()
                .proof
        );
        a.environment.intensity = 2.;
        assert_ne!(
            initial.proof,
            super::super::capture_lightmap_bake_source(&a, &assets)
                .unwrap()
                .proof
        );
    }
    #[test]
    fn sky_driven_directional_light_stays_out_of_the_static_bake() {
        use crate::canvas_scene::{CanvasWeather, CanvasWeatherState, CanvasWeatherSun};
        let mut scene = CanvasSceneSnapshot::<f32>::default();
        scene
            .lights
            .push(CanvasSceneLight::new("sun", CanvasLightKind::Directional));
        scene
            .lights
            .push(CanvasSceneLight::new("lamp", CanvasLightKind::Point));
        scene.environment.weather = Some(std::sync::Arc::new(CanvasWeather {
            forecast: None,
            full_moon_lux: None,
            new_moon_light_ratio: 0.,
            from: CanvasWeatherState::CLEAR,
            to: CanvasWeatherState {
                fog: 0.8,
                cloud_coverage: 0.7,
                ..CanvasWeatherState::CLEAR
            },
            transition_seconds: 300.,
            day_length_seconds: 1200.,
            ambient_intensity: 1.,
            base_fog: None,
            cloud: Default::default(),
            sun: Some(CanvasWeatherSun {
                slot: 0,
                light_id: "sun".into(),
                authored_lux: 20000.,
                sky_rotation_xyzw: None,
                solar: None,
            }),
        }));
        scene.resolve_weather(0.).unwrap();
        let before = scene.clone();
        scene.resolve_weather(200.).unwrap();
        assert_ne!(before.environment, scene.environment);
        assert!(before.same_baked_lighting(&scene));
        let capture = |s: &CanvasSceneSnapshot| {
            super::super::capture_lightmap_bake_source(s, &Default::default())
                .unwrap()
                .proof
        };
        assert_eq!(capture(&before), capture(&scene));
        scene.lights[1].intensity *= 2.;
        assert!(!before.same_baked_lighting(&scene));
        assert_ne!(capture(&before), capture(&scene));
    }
}
