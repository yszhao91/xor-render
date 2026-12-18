//! 七个16B分量与原统一Scene slab配对；相位只消费宿主时钟和世界原点。
use crate::canvas_scene::{CanvasAtmosphere, CanvasSceneEnvironment, EnvironmentMode};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct WeatherUniform {
    sun: [f32; 4],
    moon: [f32; 4],
    layer: [f32; 4],
    wind: [f32; 4],
    surface: [f32; 4],
    light: [f32; 4],
    celestial: [f32; 4],
}

/// 上传与历史重投影共用同一相位，返回世界 XZ 偏移（m）。
pub(in crate::canvas_wgpu::scene) fn cloud_phase(sky: &CanvasAtmosphere, seconds: f64) -> [f32; 2] {
    // 纹理空间每格2400米，256格周期。先用f64折好位移，避免长时钟/大原点的f32损失。
    let phase = |i: usize| {
        let velocity = f64::from(sky.wind_xz_mps[i]);
        let drift = if velocity == 0.0 {
            0.0
        } else {
            seconds.rem_euclid(CanvasAtmosphere::CLOUD_PERIOD_M / velocity.abs()) * velocity
        };
        // 围绕零来回平移的细雨保留毫米级f32，不把-0.01米先变成614399.99米。
        let offset =
            f64::from(sky.cloud_origin_xz_m[i]) + f64::from(sky.cloud_wind_offset_xz_m[i]) - drift;
        CanvasAtmosphere::centered_phase_m(offset)
    };
    [phase(0), phase(1)]
}
impl WeatherUniform {
    /// 原作者真太阳照度供云体与天空漫射共用；地面已经受云影，不能再作为云顶入射光。
    pub(super) fn incident_solar_lux(environment: &CanvasSceneEnvironment) -> f32 {
        environment
            .weather
            .as_ref()
            .and_then(|w| w.sun.as_ref())
            .map_or(100_000.0, |sun| sun.authored_lux)
    }

    pub(super) fn new(environment: &CanvasSceneEnvironment, seconds: f64) -> Self {
        let Some(sky) = environment.atmosphere.as_ref() else {
            return Self::default();
        };
        if environment.mode == EnvironmentMode::Disabled {
            return Self::default();
        }
        let phase = cloud_phase(sky, seconds);
        let [sx, sy, sz] = sky.sun_direction_world;
        let [mx, my, mz] = sky.moon_direction_world;
        // Rayleigh 8km、Mie 1.2km为近地标高；低太阳高度穿越更多光学气团。
        let model = crate::volumetric_fog_atmosphere::AtmosphericScattering::new();
        let height = sy.max(0.0);
        let mass = 1.0 / (height + 0.025 * (-15.0 * height).exp());
        let beta = model.rayleigh_coefficient;
        let vertical =
            [beta.x, beta.y, beta.z].map(|v| v * 8000.0 + model.mie_coefficient * 1200.0);
        // 沙尘气溶胶附加垂直光学深度；暖尘比红光更强地消除蓝光。
        let dust = [0.18, 0.28, 0.46];
        let [r, g, b] = std::array::from_fn(|i| (-(vertical[i] + sky.dust * dust[i]) * mass).exp());
        // 单位照度沿用SceneLighting的10000 lx标尺。保守双流闭合把离开直射束、
        // 向下传播的部分变成天空漫射辐亮度。除以π后可直接作为Lambert的E/π。
        let sun_lux = Self::incident_solar_lux(environment);
        let solar_cosine = sy.max(0.0);
        let optical_depth =
            0.003 * sky.cloud_thickness_m * sky.cloud_density * 0.55 / solar_cosine.max(0.12);
        let beam = (-optical_depth).exp();
        let total_down = 1.0 / (1.0 + 0.5 * (1.0 - 0.76) * optical_depth);
        let cloud_diffuse = (((f64::from(sun_lux) / 10000.0)
            * f64::from(solar_cosine * (total_down - beam).max(0.0))
            / std::f64::consts::PI)
            .min(65504.0)) as f32;
        Self {
            sun: [sx, sy, sz, sky.cloud_shadow_strength],
            moon: [mx, my, mz, f32::from(sky.cloud_view_steps)],
            layer: [
                sky.cloud_base_height_m as f32,
                sky.cloud_thickness_m,
                sky.cloud_coverage,
                sky.cloud_density,
            ],
            wind: [sky.wind_xz_mps[0], sky.wind_xz_mps[1], phase[0], phase[1]],
            surface: [sky.rain, sky.snow, sky.wetness, sky.snow_cover],
            light: [sky.lightning_flash, sky.dust, sky.dust_cover, cloud_diffuse],
            celestial: [sky.moon_illuminated_fraction, r, g, b],
        }
    }

    /// 作者光色乘以同天空中的入射透射率；独立方向灯、CAD和无天气场景沿原照明。
    pub(super) fn directional_radiance(self, direction: [f32; 4], mut value: [f32; 4]) -> [f32; 4] {
        let aligned =
            -(direction[0] * self.sun[0] + direction[1] * self.sun[1] + direction[2] * self.sun[2]);
        if self.moon[3] > 0.0 && aligned >= 0.995 {
            value[0] *= self.celestial[1];
            value[1] *= self.celestial[2];
            value[2] *= self.celestial[3];
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wind_phase_preserves_centimetres_and_period_across_zero() {
        let mut e = CanvasSceneEnvironment {
            atmosphere: Some(CanvasAtmosphere {
                wind_xz_mps: [0.01, -0.01],
                ..Default::default()
            }),
            ..Default::default()
        };
        let first = WeatherUniform::new(&e, 1.0);
        assert_eq!(&first.wind[2..], &[-0.01, 0.01]);
        let sky = e.atmosphere.as_mut().unwrap();
        sky.wind_xz_mps = [1.0, -1.0];
        let phase = WeatherUniform::new(&e, 614400.01);
        assert!((phase.wind[2] + 0.01).abs() < 1e-7 && (phase.wind[3] - 0.01).abs() < 1e-7);
        let phase = WeatherUniform::new(&e, 307201.0);
        assert_eq!(&phase.wind[2..], &[307199., -307199.]);
    }
}
