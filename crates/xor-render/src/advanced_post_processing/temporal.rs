//! 原所有者的temporal职责；复用同一模型和执行合同。
use super::*;

/// TAA（时间抗锯齿）
#[derive(Debug)]
pub struct TAAPass {
    /// 历史缓冲
    pub history_buffer: TextureHandle,
    /// 混合因子
    pub blend_factor: f32,
    /// 抖动模式索引
    pub jitter_index: usize,
    /// 抖动模式（Halton序列）
    pub jitter_pattern: Vec<Vec2>,
}

impl TAAPass {
    pub fn new() -> Self {
        let mut pass = Self {
            history_buffer: 0,
            blend_factor: 0.1,
            jitter_index: 0,
            jitter_pattern: Vec::new(),
        };
        pass.generate_jitter_pattern(16);
        pass
    }

    /// 生成Halton抖动序列
    pub(super) fn generate_jitter_pattern(&mut self, count: usize) {
        self.jitter_pattern.clear();

        for i in 0..count {
            let x = Self::halton(i, 2);
            let y = Self::halton(i, 3);
            self.jitter_pattern
                .push(Vec2::new(x * 2.0 - 1.0, y * 2.0 - 1.0));
        }
    }

    /// Halton序列
    pub(super) fn halton(index: usize, base: u32) -> f32 {
        let mut result = 0.0;
        let mut f = 1.0;
        let mut i = index;

        while i > 0 {
            f /= base as f32;
            result += f * (i % base as usize) as f32;
            i /= base as usize;
        }

        result
    }

    /// 获取当前抖动偏移
    pub fn get_jitter(&self) -> Vec2 {
        self.jitter_pattern[self.jitter_index % self.jitter_pattern.len()]
    }

    /// 前进到下一帧
    pub fn advance_frame(&mut self) {
        self.jitter_index = (self.jitter_index + 1) % self.jitter_pattern.len();
    }

    /// 混合当前帧和历史帧
    pub fn blend(&self, current: Vec3, history: Vec3) -> Vec3 {
        current * self.blend_factor + history * (1.0 - self.blend_factor)
    }

    /// 计算运动矢量
    pub fn compute_motion_vector(&self, current_pos: Vec2, previous_pos: Vec2) -> Vec2 {
        current_pos - previous_pos
    }
}

impl Default for TAAPass {
    fn default() -> Self {
        Self::new()
    }
}
