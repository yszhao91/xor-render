//! 原所有者的shadows职责；复用同一模型和执行合同。
use super::*;

/// 阴影级联
#[derive(Debug, Clone)]
pub struct ShadowCascade {
    /// 级联索引
    pub index: u32,
    /// 分割距离（近平面）
    pub split_near: f32,
    /// 分割距离（远平面）
    pub split_far: f32,
    /// 阴影贴图分辨率
    pub resolution: u32,
    /// 视图投影矩阵
    pub view_proj: Mat4,
}

impl ShadowCascade {
    pub fn new(index: u32, split_near: f32, split_far: f32, resolution: u32) -> Self {
        Self {
            index,
            split_near,
            split_far,
            resolution,
            view_proj: Mat4::IDENTITY,
        }
    }
}

/// 级联阴影贴图
#[derive(Debug)]
pub struct CascadedShadowMap {
    /// 级联列表
    pub cascades: Vec<ShadowCascade>,
    /// 阴影贴图句柄
    pub shadow_maps: Vec<TextureHandle>,
    /// PCF采样半径
    pub pcf_radius: f32,
    /// 阴影偏移
    pub shadow_bias: f32,
}

impl CascadedShadowMap {
    /// 创建级联阴影贴图
    pub fn new(cascade_count: u32, base_resolution: u32) -> Self {
        let mut cascades: Vec<ShadowCascade> = Vec::new();
        let mut shadow_maps: Vec<TextureHandle> = Vec::new();

        // 使用对数分割计算级联距离
        let lambda = 0.5f32; // 混合因子
        let near = 0.1f32;
        let far = 100.0f32;

        for i in 0..cascade_count {
            let p = (i + 1) as f32 / cascade_count as f32;
            let log_split = near * (far / near).powf(p);
            let uniform_split = near + (far - near) * p;
            let split_far = lambda * log_split + (1.0 - lambda) * uniform_split;

            let split_near = if i == 0 {
                near
            } else {
                cascades[i as usize - 1].split_far
            };

            let resolution = base_resolution >> i; // 每级联分辨率减半
            cascades.push(ShadowCascade::new(i, split_near, split_far, resolution));
            shadow_maps.push(i as u64 + 1);
        }

        Self {
            cascades,
            shadow_maps,
            pcf_radius: 2.0,
            shadow_bias: 0.005,
        }
    }

    /// 获取级联数量
    pub fn cascade_count(&self) -> usize {
        self.cascades.len()
    }

    /// 根据距离选择级联
    pub fn select_cascade(&self, distance: f32) -> Option<&ShadowCascade> {
        self.cascades
            .iter()
            .find(|c| distance >= c.split_near && distance < c.split_far)
    }
}
