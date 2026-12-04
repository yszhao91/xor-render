//! 原所有者的tone_bloom职责；复用同一模型和执行合同。
use super::*;

/// 色调映射类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TonemapOperator {
    None,
    ACES,
    Reinhard,
    Uncharted2,
    Filmic,
}

/// 色调映射效果
#[derive(Debug, Clone)]
pub struct TonemapEffect {
    pub operator: TonemapOperator,
    pub exposure: f32,
    pub enabled: bool,
}

impl TonemapEffect {
    pub fn new(operator: TonemapOperator) -> Self {
        Self {
            operator,
            exposure: 1.0,
            enabled: true,
        }
    }

    pub fn apply(&self, color: Vec3) -> Vec3 {
        if !self.enabled {
            return color;
        }

        let exposed = color * self.exposure;

        match self.operator {
            TonemapOperator::None => exposed,
            TonemapOperator::ACES => self.aces(exposed),
            TonemapOperator::Reinhard => self.reinhard(exposed),
            TonemapOperator::Uncharted2 => self.uncharted2(exposed),
            TonemapOperator::Filmic => self.filmic(exposed),
        }
    }

    pub(super) fn aces(&self, color: Vec3) -> Vec3 {
        let a = 2.51;
        let b = 0.03;
        let c = 2.43;
        let d = 0.59;
        let e = 0.14;
        (color * (color * a + Vec3::splat(b)))
            / (color * (color * c + Vec3::splat(d)) + Vec3::splat(e))
    }

    pub(super) fn reinhard(&self, color: Vec3) -> Vec3 {
        color / (color + Vec3::ONE)
    }

    pub(super) fn uncharted2(&self, color: Vec3) -> Vec3 {
        let a = 0.15;
        let b = 0.50;
        let c = 0.10;
        let d = 0.20;
        let e = 0.02;
        let f = 0.30;
        ((color * (color * a + Vec3::splat(c * b)) + Vec3::splat(d * e))
            / (color * (color * a + Vec3::splat(b)) + Vec3::splat(d * f)))
            - Vec3::splat(e / f)
    }

    pub(super) fn filmic(&self, color: Vec3) -> Vec3 {
        let x = (color - Vec3::splat(0.004)).max(Vec3::ZERO);
        (x * (x * 6.2 + Vec3::splat(0.5))) / (x * (x * 6.2 + Vec3::splat(1.7)) + Vec3::splat(0.06))
    }
}

/// Bloom效果
#[derive(Debug, Clone)]
pub struct BloomEffect {
    pub threshold: f32,
    pub intensity: f32,
    pub radius: f32,
    pub blend_mode: BloomBlendMode,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BloomBlendMode {
    Additive,
    Screen,
    SoftLight,
}

impl Default for BloomEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl BloomEffect {
    pub fn new() -> Self {
        Self {
            threshold: 1.0,
            intensity: 0.5,
            radius: 1.0,
            blend_mode: BloomBlendMode::Additive,
            enabled: true,
        }
    }

    pub fn extract_bright(&self, color: Vec3) -> Vec3 {
        let brightness = color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        if brightness > self.threshold {
            color * ((brightness - self.threshold) / brightness)
        } else {
            Vec3::ZERO
        }
    }

    pub fn blend(&self, base: Vec3, bloom: Vec3) -> Vec3 {
        if !self.enabled {
            return base;
        }

        let bloom_scaled = bloom * self.intensity;

        match self.blend_mode {
            BloomBlendMode::Additive => base + bloom_scaled,
            BloomBlendMode::Screen => Vec3::ONE - (Vec3::ONE - base) * (Vec3::ONE - bloom_scaled),
            BloomBlendMode::SoftLight => {
                if bloom_scaled.x < 0.5 {
                    base * (2.0 * bloom_scaled + base * (Vec3::ONE - 2.0 * bloom_scaled))
                } else {
                    base + (2.0 * bloom_scaled - Vec3::ONE) * (base.sqrt() - base)
                }
            }
        }
    }
}
