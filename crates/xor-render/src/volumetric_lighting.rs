use rcmg_game::Vec3;

/// 体积光源
#[derive(Debug, Clone)]
pub struct VolumetricLight {
    /// 光源位置
    position: Vec3,
    /// 光源方向（聚光灯）
    direction: Option<Vec3>,
    /// 光源颜色
    color: Vec3,
    /// 光源强度
    intensity: f32,
    /// 影响范围
    range: f32,
    /// 聚光灯内角（弧度）
    inner_cone_angle: Option<f32>,
    /// 聚光灯外角（弧度）
    outer_cone_angle: Option<f32>,
}

impl VolumetricLight {
    /// 创建点光源
    pub fn point(position: Vec3, color: Vec3, intensity: f32, range: f32) -> Self {
        Self {
            position,
            direction: None,
            color,
            intensity,
            range,
            inner_cone_angle: None,
            outer_cone_angle: None,
        }
    }

    /// 创建聚光灯
    pub fn spot(
        position: Vec3,
        direction: Vec3,
        color: Vec3,
        intensity: f32,
        range: f32,
        inner_angle: f32,
        outer_angle: f32,
    ) -> Self {
        Self {
            position,
            direction: Some(direction.normalize()),
            color,
            intensity,
            range,
            inner_cone_angle: Some(inner_angle),
            outer_cone_angle: Some(outer_angle),
        }
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    pub fn color(&self) -> Vec3 {
        self.color
    }

    pub fn intensity(&self) -> f32 {
        self.intensity
    }

    pub fn range(&self) -> f32 {
        self.range
    }

    /// 计算点的光照衰减
    pub fn calculate_attenuation(&self, point: Vec3) -> f32 {
        let distance = (point - self.position).length();
        if distance > self.range {
            return 0.0;
        }

        // 距离衰减
        let distance_attenuation = (1.0 - distance / self.range).max(0.0).powi(2);

        // 聚光灯角度衰减
        if let (Some(dir), Some(inner), Some(outer)) =
            (self.direction, self.inner_cone_angle, self.outer_cone_angle)
        {
            let to_point = (point - self.position).normalize();
            let cos_angle = dir.dot(to_point);
            let angle = cos_angle.acos();

            if angle > outer {
                0.0
            } else if angle < inner {
                distance_attenuation
            } else {
                let t = (outer - angle) / (outer - inner);
                distance_attenuation * t
            }
        } else {
            distance_attenuation
        }
    }

    /// 计算散射光照
    pub fn calculate_scattering(
        &self,
        point: Vec3,
        view_dir: Vec3,
        coefficients: &ScatteringCoefficients,
    ) -> Vec3 {
        let to_light = (self.position - point).normalize();
        let attenuation = self.calculate_attenuation(point);

        if attenuation <= 0.0 {
            return Vec3::ZERO;
        }

        // 计算相位函数
        let cos_theta = view_dir.dot(to_light);
        let phase = coefficients.phase_function(cos_theta);

        // 散射光照
        self.color * self.intensity * attenuation * phase * coefficients.scattering
    }
}

/// 体积光照系统
pub struct VolumetricLighting {
    lights: Vec<VolumetricLight>,
    settings: VolumeSettings,
}

impl VolumetricLighting {
    pub fn new(settings: VolumeSettings) -> Self {
        Self {
            lights: Vec::new(),
            settings,
        }
    }

    pub fn add_light(&mut self, light: VolumetricLight) {
        self.lights.push(light);
    }

    pub fn clear_lights(&mut self) {
        self.lights.clear();
    }

    pub fn light_count(&self) -> usize {
        self.lights.len()
    }

    pub fn settings(&self) -> &VolumeSettings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: VolumeSettings) {
        self.settings = settings;
    }

    /// 光线步进计算体积光照
    pub fn ray_march(&self, ray_origin: Vec3, ray_dir: Vec3, max_distance: f32) -> Vec3 {
        let step_count = self.settings.ray_marching.step_count;
        let step_size =
            (max_distance / step_count as f32).min(self.settings.ray_marching.step_size());
        let mut accumulated_light = Vec3::ZERO;
        let mut transmittance = 1.0;

        for i in 0..step_count {
            let t = (i as f32 + 0.5) * step_size;
            if t > max_distance {
                break;
            }

            let sample_pos = ray_origin + ray_dir * t;

            // 采样密度（这里使用常量密度，实际应该从密度场采样）
            let density = self.settings.density_scale;

            // 计算散射光照
            let mut in_scattering = Vec3::ZERO;
            for light in &self.lights {
                in_scattering +=
                    light.calculate_scattering(sample_pos, -ray_dir, &self.settings.coefficients);
            }

            // 累积光照
            let sample_transmittance =
                (-self.settings.coefficients.extinction * density * step_size).exp();
            accumulated_light += in_scattering * transmittance * density * step_size;
            transmittance *= sample_transmittance;

            if transmittance < 0.01 {
                break;
            }
        }

        accumulated_light
    }
}

#[cfg(test)]
mod tests;

#[path = "volumetric_lighting/settings.rs"]
mod settings;
pub use settings::RayMarchingParams;
pub use settings::ScatteringCoefficients;
pub use settings::VolumeSettings;
