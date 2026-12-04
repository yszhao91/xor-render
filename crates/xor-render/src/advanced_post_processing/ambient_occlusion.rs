//! 原所有者的ambient_occlusion职责；复用同一模型和执行合同。
use super::*;

/// SSAO（屏幕空间环境光遮蔽）
#[derive(Debug)]
pub struct SSAOPass {
    /// 采样数量
    pub sample_count: u32,
    /// 采样半径
    pub radius: f32,
    /// 深度偏移
    pub bias: f32,
    /// 采样核心
    pub kernel: Vec<Vec3>,
    /// 噪声纹理
    pub noise_texture: TextureHandle,
}

impl SSAOPass {
    pub fn new(sample_count: u32, radius: f32) -> Self {
        let mut pass = Self {
            sample_count,
            radius,
            bias: 0.025,
            kernel: Vec::new(),
            noise_texture: 0,
        };
        pass.generate_kernel();
        pass
    }

    /// 生成半球采样核心
    pub(super) fn generate_kernel(&mut self) {
        self.kernel.clear();

        for i in 0..self.sample_count {
            // 使用简单的伪随机生成
            let seed = (i as u64 * 2654435761u64) as f32 / u32::MAX as f32;
            let x = (seed * 2.0 - 1.0).sin();
            let y = (seed * 3.0 - 1.5).cos();
            let z = (seed * 1.5).abs();

            let sample = Vec3::new(x, y, z).normalize();

            // 缩放到半球内
            let scale = i as f32 / self.sample_count as f32;
            let scale = 0.1 + scale * scale * 0.9; // 更多采样靠近中心

            self.kernel.push(sample * scale);
        }
    }

    /// 计算遮蔽因子
    pub fn compute_occlusion(&self, sample_depth: f32, center_depth: f32) -> f32 {
        let range_check = (center_depth - sample_depth).abs();
        let range_check = if range_check <= self.radius { 1.0 } else { 0.0 };

        // sample在中心前面（深度更小）才有遮蔽
        let occlusion = if sample_depth < center_depth - self.bias {
            1.0
        } else {
            0.0
        };

        occlusion * range_check
    }
}
