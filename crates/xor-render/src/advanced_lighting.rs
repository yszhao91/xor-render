/// 高级光照系统
///
/// 提供级联阴影贴图、全局光照、光探针、光体积等高级光照特性
use rcmg_core::Mat4;
use rcmg_game::Vec3;

/// 纹理句柄
pub type TextureHandle = u64;

/// 光体积形状
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VolumeShape {
    Sphere,
    Box,
    Cone,
}

/// 衰减曲线
#[derive(Debug, Clone, Copy)]
pub struct AttenuationCurve {
    /// 常数项
    pub constant: f32,
    /// 线性项
    pub linear: f32,
    /// 二次项
    pub quadratic: f32,
}

impl AttenuationCurve {
    pub fn new(constant: f32, linear: f32, quadratic: f32) -> Self {
        Self {
            constant,
            linear,
            quadratic,
        }
    }

    /// 计算衰减
    pub fn evaluate(&self, distance: f32) -> f32 {
        let denom = self.constant + self.linear * distance + self.quadratic * distance * distance;
        1.0 / denom.max(0.0001)
    }
}

/// 光体积
#[derive(Debug, Clone)]
pub struct LightVolume {
    /// 形状
    pub shape: VolumeShape,
    /// 位置
    pub position: Vec3,
    /// 半径/尺寸
    pub size: f32,
    /// 方向（用于锥体）
    pub direction: Vec3,
    /// 锥体角度（弧度）
    pub cone_angle: f32,
    /// 衰减曲线
    pub attenuation: AttenuationCurve,
    /// 光照颜色
    pub color: Vec3,
    /// 光照强度
    pub intensity: f32,
}

impl LightVolume {
    /// 创建球形光体积
    pub fn sphere(position: Vec3, radius: f32, color: Vec3, intensity: f32) -> Self {
        Self {
            shape: VolumeShape::Sphere,
            position,
            size: radius,
            direction: Vec3::Y,
            cone_angle: 0.0,
            attenuation: AttenuationCurve::new(1.0, 0.09, 0.032),
            color,
            intensity,
        }
    }

    /// 创建锥形光体积（聚光灯）
    pub fn cone(
        position: Vec3,
        direction: Vec3,
        radius: f32,
        angle: f32,
        color: Vec3,
        intensity: f32,
    ) -> Self {
        Self {
            shape: VolumeShape::Cone,
            position,
            size: radius,
            direction: direction.normalize(),
            cone_angle: angle,
            attenuation: AttenuationCurve::new(1.0, 0.09, 0.032),
            color,
            intensity,
        }
    }

    /// 计算点的光照贡献
    pub fn evaluate(&self, point: Vec3, normal: Vec3) -> Vec3 {
        let to_light = self.position - point;
        let distance = to_light.length();

        if distance > self.size {
            return Vec3::ZERO;
        }

        let light_dir = to_light / distance;

        // 检查锥体角度
        if self.shape == VolumeShape::Cone {
            let spot_factor = light_dir.dot(-self.direction);
            let cos_angle = self.cone_angle.cos();
            if spot_factor < cos_angle {
                return Vec3::ZERO;
            }
        }

        // 计算衰减
        let attenuation = self.attenuation.evaluate(distance);

        // 计算漫反射
        let ndotl = normal.dot(light_dir).max(0.0);

        self.color * self.intensity * attenuation * ndotl
    }
}

/// 全局光照系统
#[derive(Debug)]
pub struct GlobalIllumination {
    /// 光探针网格
    pub probe_grid: LightProbeGrid,
    /// 间接光照强度
    pub indirect_intensity: f32,
    /// 是否启用
    pub enabled: bool,
}

impl GlobalIllumination {
    pub fn new(grid_size: [u32; 3], cell_size: f32, origin: Vec3) -> Self {
        Self {
            probe_grid: LightProbeGrid::new(grid_size, cell_size, origin),
            indirect_intensity: 1.0,
            enabled: true,
        }
    }

    /// 计算间接光照
    pub fn evaluate_indirect(&self, position: Vec3, normal: Vec3) -> Vec3 {
        if !self.enabled {
            return Vec3::ZERO;
        }

        let sh = self.probe_grid.sample(position);
        sh.evaluate(normal) * self.indirect_intensity
    }
}

#[cfg(test)]
mod tests;

#[path = "advanced_lighting/probes.rs"]
mod probes;
pub use probes::LightProbe;
pub use probes::LightProbeGrid;
pub use probes::SphericalHarmonics;
#[path = "advanced_lighting/shadows.rs"]
mod shadows;
pub use shadows::CascadedShadowMap;
pub use shadows::ShadowCascade;
