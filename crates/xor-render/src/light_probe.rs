/// 光照探针系统
///
/// 用于存储和查询预计算的环境光照信息
use rcmg_game::Vec3;
use serde::{Deserialize, Serialize};

/// 球谐函数系数（3阶，9个系数）
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SphericalHarmonics {
    /// RGB 通道的球谐系数 \[9\]\[3\]
    pub coefficients: [[f32; 3]; 9],
}

impl SphericalHarmonics {
    /// 创建零初始化的球谐系数
    pub fn zero() -> Self {
        Self {
            coefficients: [[0.0; 3]; 9],
        }
    }

    /// 从环境光颜色创建简单的球谐系数
    pub fn from_ambient(color: [f32; 3]) -> Self {
        let mut sh = Self::zero();
        // L0 band (DC component)
        sh.coefficients[0] = [
            color[0] * 0.282095,
            color[1] * 0.282095,
            color[2] * 0.282095,
        ];
        sh
    }

    /// 评估球谐函数（给定方向）
    pub fn evaluate(&self, direction: Vec3) -> [f32; 3] {
        let dir = direction.normalize();
        let x = dir.x;
        let y = dir.y;
        let z = dir.z;

        // 球谐基函数
        let sh_basis = [
            0.282095,                       // Y0,0
            0.488603 * y,                   // Y1,-1
            0.488603 * z,                   // Y1,0
            0.488603 * x,                   // Y1,1
            1.092548 * x * y,               // Y2,-2
            1.092548 * y * z,               // Y2,-1
            0.315392 * (3.0 * z * z - 1.0), // Y2,0
            1.092548 * x * z,               // Y2,1
            0.546274 * (x * x - y * y),     // Y2,2
        ];

        let mut result = [0.0; 3];
        for (coeff, &basis) in self.coefficients.iter().zip(sh_basis.iter()) {
            result[0] += coeff[0] * basis;
            result[1] += coeff[1] * basis;
            result[2] += coeff[2] * basis;
        }

        result
    }

    /// 添加另一个球谐系数
    pub fn add(&mut self, other: &SphericalHarmonics, weight: f32) {
        for i in 0..9 {
            self.coefficients[i][0] += other.coefficients[i][0] * weight;
            self.coefficients[i][1] += other.coefficients[i][1] * weight;
            self.coefficients[i][2] += other.coefficients[i][2] * weight;
        }
    }

    /// 缩放球谐系数
    pub fn scale(&mut self, scale: f32) {
        for i in 0..9 {
            self.coefficients[i][0] *= scale;
            self.coefficients[i][1] *= scale;
            self.coefficients[i][2] *= scale;
        }
    }
}

impl Default for SphericalHarmonics {
    fn default() -> Self {
        Self::zero()
    }
}

/// 光照探针
#[derive(Debug, Clone)]
pub struct LightProbe {
    /// 探针位置
    pub position: Vec3,
    /// 球谐系数
    pub sh: SphericalHarmonics,
    /// 探针半径（影响范围）
    pub radius: f32,
    /// 探针强度
    pub intensity: f32,
}

impl LightProbe {
    /// 创建新的光照探针
    pub fn new(position: Vec3, radius: f32) -> Self {
        Self {
            position,
            sh: SphericalHarmonics::zero(),
            radius,
            intensity: 1.0,
        }
    }

    /// 从环境光创建探针
    pub fn from_ambient(position: Vec3, radius: f32, color: [f32; 3]) -> Self {
        Self {
            position,
            sh: SphericalHarmonics::from_ambient(color),
            radius,
            intensity: 1.0,
        }
    }

    /// 计算探针对给定点的权重
    pub fn calculate_weight(&self, point: Vec3) -> f32 {
        let distance = self.position.distance(point);
        if distance > self.radius {
            return 0.0;
        }

        // 平滑衰减
        let t = distance / self.radius;
        let falloff = (1.0 - t * t).powi(2);
        falloff * self.intensity
    }

    /// 评估探针在给定点和方向的光照
    pub fn evaluate(&self, point: Vec3, direction: Vec3) -> [f32; 3] {
        let weight = self.calculate_weight(point);
        if weight <= 0.0 {
            return [0.0, 0.0, 0.0];
        }

        let irradiance = self.sh.evaluate(direction);
        [
            irradiance[0] * weight,
            irradiance[1] * weight,
            irradiance[2] * weight,
        ]
    }
}

/// 光照探针网格
#[derive(Debug, Clone)]
pub struct LightProbeGrid {
    /// 探针列表
    probes: Vec<LightProbe>,
    /// 网格原点
    origin: Vec3,
    /// 网格尺寸
    size: Vec3,
    /// 网格分辨率 (x, y, z)
    resolution: (usize, usize, usize),
}

impl LightProbeGrid {
    /// 创建新的光照探针网格
    pub fn new(origin: Vec3, size: Vec3, resolution: (usize, usize, usize)) -> Self {
        let (res_x, res_y, res_z) = resolution;
        let mut probes = Vec::with_capacity(res_x * res_y * res_z);

        let cell_size = Vec3::new(
            size.x / res_x as f32,
            size.y / res_y as f32,
            size.z / res_z as f32,
        );

        let probe_radius = cell_size.length() * 0.5;

        for z in 0..res_z {
            for y in 0..res_y {
                for x in 0..res_x {
                    let position = origin
                        + Vec3::new(
                            (x as f32 + 0.5) * cell_size.x,
                            (y as f32 + 0.5) * cell_size.y,
                            (z as f32 + 0.5) * cell_size.z,
                        );

                    probes.push(LightProbe::new(position, probe_radius));
                }
            }
        }

        Self {
            probes,
            origin,
            size,
            resolution,
        }
    }

    /// 获取探针数量
    pub fn probe_count(&self) -> usize {
        self.probes.len()
    }

    /// 获取探针
    pub fn probe(&self, index: usize) -> Option<&LightProbe> {
        self.probes.get(index)
    }

    /// 获取可变探针
    pub fn probe_mut(&mut self, index: usize) -> Option<&mut LightProbe> {
        self.probes.get_mut(index)
    }

    /// 查询给定点的光照（混合最近的探针）
    pub fn query(&self, point: Vec3, direction: Vec3) -> [f32; 3] {
        let mut total_weight = 0.0;
        let mut result = [0.0; 3];

        // 找到最近的探针并混合
        for probe in &self.probes {
            let weight = probe.calculate_weight(point);
            if weight > 0.0 {
                let irradiance = probe.sh.evaluate(direction);
                result[0] += irradiance[0] * weight;
                result[1] += irradiance[1] * weight;
                result[2] += irradiance[2] * weight;
                total_weight += weight;
            }
        }

        if total_weight > 0.0 {
            result[0] /= total_weight;
            result[1] /= total_weight;
            result[2] /= total_weight;
        }

        result
    }

    /// 获取网格信息
    pub fn origin(&self) -> Vec3 {
        self.origin
    }

    pub fn size(&self) -> Vec3 {
        self.size
    }

    pub fn resolution(&self) -> (usize, usize, usize) {
        self.resolution
    }
}

#[cfg(test)]
mod tests;
