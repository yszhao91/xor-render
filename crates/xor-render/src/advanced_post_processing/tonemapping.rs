//! 原所有者的tonemapping职责；复用同一模型和执行合同。
use super::*;

/// 色调映射类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TonemapOperator {
    /// ACES色调映射
    ACES,
    /// Reinhard色调映射
    Reinhard,
    /// Uncharted 2色调映射
    Uncharted2,
    /// 线性（无色调映射）
    Linear,
}

/// 色调映射器
#[derive(Debug, Clone)]
pub struct Tonemapper {
    /// 色调映射算子
    pub operator: TonemapOperator,
    /// 曝光值
    pub exposure: f32,
    /// 白点
    pub white_point: f32,
}

impl Tonemapper {
    pub fn new(operator: TonemapOperator) -> Self {
        Self {
            operator,
            exposure: 1.0,
            white_point: 11.2,
        }
    }

    /// 应用色调映射
    pub fn tonemap(&self, color: Vec3) -> Vec3 {
        let exposed = color * self.exposure;

        match self.operator {
            TonemapOperator::ACES => self.aces(exposed),
            TonemapOperator::Reinhard => self.reinhard(exposed),
            TonemapOperator::Uncharted2 => self.uncharted2(exposed),
            TonemapOperator::Linear => exposed,
        }
    }

    /// ACES色调映射
    pub(super) fn aces(&self, color: Vec3) -> Vec3 {
        let a = 2.51;
        let b = 0.03;
        let c = 2.43;
        let d = 0.59;
        let e = 0.14;

        let numerator = color * (color * a + Vec3::splat(b));
        let denominator = color * (color * c + Vec3::splat(d)) + Vec3::splat(e);

        (numerator / denominator).clamp(Vec3::ZERO, Vec3::ONE)
    }

    /// Reinhard色调映射
    pub(super) fn reinhard(&self, color: Vec3) -> Vec3 {
        color / (color + Vec3::ONE)
    }

    /// Uncharted 2色调映射
    pub(super) fn uncharted2(&self, color: Vec3) -> Vec3 {
        let a = 0.15;
        let b = 0.50;
        let c = 0.10;
        let d = 0.20;
        let e = 0.02;
        let f = 0.30;

        let apply = |x: Vec3| {
            ((x * (x * a + Vec3::splat(c * b)) + Vec3::splat(d * e))
                / (x * (x * a + Vec3::splat(b)) + Vec3::splat(d * f)))
                - Vec3::splat(e / f)
        };

        let curr = apply(color);
        let white_scale = Vec3::ONE / apply(Vec3::splat(self.white_point));

        curr * white_scale
    }
}
