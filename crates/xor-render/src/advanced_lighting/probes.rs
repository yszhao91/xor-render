//! 原所有者的probes职责；复用同一模型和执行合同。
use super::*;

/// 球谐函数系数（9个系数，RGB三通道）
#[derive(Debug, Clone, Copy)]
pub struct SphericalHarmonics {
    /// SH系数（L0, L1, L2）
    pub coefficients: [Vec3; 9],
}

impl SphericalHarmonics {
    /// 创建零初始化的SH
    pub fn zero() -> Self {
        Self {
            coefficients: [Vec3::ZERO; 9],
        }
    }

    /// 从方向光编码
    pub fn from_directional_light(direction: Vec3, color: Vec3) -> Self {
        let mut sh = Self::zero();
        let dir = direction.normalize();

        // L0 (常数项)
        sh.coefficients[0] = color * 0.282095;

        // L1 (线性项)
        sh.coefficients[1] = color * 0.488603 * dir.y;
        sh.coefficients[2] = color * 0.488603 * dir.z;
        sh.coefficients[3] = color * 0.488603 * dir.x;

        sh
    }

    /// 解码SH到指定方向
    pub fn evaluate(&self, direction: Vec3) -> Vec3 {
        let dir = direction.normalize();
        let mut result = Vec3::ZERO;

        // L0
        result += self.coefficients[0] * 0.282095;

        // L1
        result += self.coefficients[1] * 0.488603 * dir.y;
        result += self.coefficients[2] * 0.488603 * dir.z;
        result += self.coefficients[3] * 0.488603 * dir.x;

        result
    }

    /// 添加另一个SH
    pub fn add(&mut self, other: &SphericalHarmonics, weight: f32) {
        for i in 0..9 {
            self.coefficients[i] += other.coefficients[i] * weight;
        }
    }
}

/// 光探针
#[derive(Debug, Clone)]
pub struct LightProbe {
    /// 位置
    pub position: Vec3,
    /// 球谐函数系数
    pub sh: SphericalHarmonics,
    /// 是否已烘焙
    pub baked: bool,
}

impl LightProbe {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            sh: SphericalHarmonics::zero(),
            baked: false,
        }
    }
}

/// 光探针网格
#[derive(Debug)]
pub struct LightProbeGrid {
    /// 探针列表
    pub probes: Vec<LightProbe>,
    /// 网格尺寸 (x, y, z)
    pub grid_size: [u32; 3],
    /// 单元格大小
    pub cell_size: f32,
    /// 网格原点
    pub origin: Vec3,
}

impl LightProbeGrid {
    /// 创建光探针网格
    pub fn new(grid_size: [u32; 3], cell_size: f32, origin: Vec3) -> Self {
        let mut probes = Vec::new();

        for z in 0..grid_size[2] {
            for y in 0..grid_size[1] {
                for x in 0..grid_size[0] {
                    let position = origin
                        + Vec3::new(
                            x as f32 * cell_size,
                            y as f32 * cell_size,
                            z as f32 * cell_size,
                        );
                    probes.push(LightProbe::new(position));
                }
            }
        }

        Self {
            probes,
            grid_size,
            cell_size,
            origin,
        }
    }

    /// 获取探针数量
    pub fn probe_count(&self) -> usize {
        self.probes.len()
    }

    /// 根据位置采样光照（三线性插值）
    pub fn sample(&self, position: Vec3) -> SphericalHarmonics {
        let local_pos = position - self.origin;
        let grid_pos = local_pos / self.cell_size;

        // 网格坐标
        let x = grid_pos
            .x
            .floor()
            .max(0.0)
            .min((self.grid_size[0] - 2) as f32) as u32;
        let y = grid_pos
            .y
            .floor()
            .max(0.0)
            .min((self.grid_size[1] - 2) as f32) as u32;
        let z = grid_pos
            .z
            .floor()
            .max(0.0)
            .min((self.grid_size[2] - 2) as f32) as u32;

        // 插值权重
        let fx = grid_pos.x.fract();
        let fy = grid_pos.y.fract();
        let fz = grid_pos.z.fract();

        // 三线性插值
        let mut result = SphericalHarmonics::zero();

        for dz in 0..2 {
            for dy in 0..2 {
                for dx in 0..2 {
                    let idx = self.get_probe_index(x + dx, y + dy, z + dz);
                    if let Some(probe) = self.probes.get(idx) {
                        let weight = (if dx == 0 { 1.0 - fx } else { fx })
                            * (if dy == 0 { 1.0 - fy } else { fy })
                            * (if dz == 0 { 1.0 - fz } else { fz });
                        result.add(&probe.sh, weight);
                    }
                }
            }
        }

        result
    }

    /// 获取探针索引
    pub(super) fn get_probe_index(&self, x: u32, y: u32, z: u32) -> usize {
        (z * self.grid_size[1] * self.grid_size[0] + y * self.grid_size[0] + x) as usize
    }
}
