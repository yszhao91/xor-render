//! 规范高度源的局部笔刷；一个 stroke 生成一次不可变来源，不维护第二作者高度集合。
use super::{HeightfieldLimits, HeightfieldPayload, payload::invalid};
use serde::{Deserialize, Serialize};
use xor_base::XorResult;

mod kernel;
#[cfg(test)]
mod tests;

/// 基础高程笔刷；升降的强度是局部米，平滑强度是邻域平均的混合比例。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeightfieldBrushMode {
    Raise,
    Lower,
    Smooth,
    /// 向给定的局部 Y 标高挖填。
    Level,
}

/// 一个可持久化 stroke；点按顺序叠加，坐标沿原地形中心原点的局部 XZ 米制。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldBrushRecipe {
    pub version: u32,
    pub mode: HeightfieldBrushMode,
    pub points: Vec<[f32; 2]>,
    pub radius_m: f32,
    pub strength: f32,
    /// 仅定标高模式必填，以地形局部原点为零，允许负值，单位 m。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_m: Option<f32>,
}

/// 只包含新规范来源与实际变化范围；bounds 为含端点的 [xmin,zmin,xmax,zmax]。
#[derive(Debug)]
pub struct HeightfieldBrushResult {
    pub payload: HeightfieldPayload,
    pub changed_samples: u32,
    pub bounds: Option<[u32; 4]>,
}

impl HeightfieldBrushRecipe {
    /// 校验并执行有界 stroke；局部核之外位型不变，失败从不修改输入 Arc。
    pub fn apply(
        &self,
        source: &HeightfieldPayload,
        size: [f32; 3],
        limits: HeightfieldLimits,
    ) -> XorResult<HeightfieldBrushResult> {
        self.validate(size)?;
        // 源、目标 Vec/Arc 转换与最大邻域快照一并预检，不隐藏额外大数组。
        limits.checked_bytes(source.width(), source.height(), 4)?;
        let rectangles = self
            .points
            .iter()
            .map(|point| kernel::rectangle(source, size, *point, self.radius_m))
            .collect::<Vec<_>>();
        let visits = rectangles
            .iter()
            .map(|r| u64::from(r[2] - r[0] + 1) * u64::from(r[3] - r[1] + 1))
            .sum::<u64>();
        if visits > 8_388_608 {
            return Err(invalid("单次笔刷访问超过 8388608 样本，请减少点数或半径"));
        }
        let mut values = Vec::new();
        values
            .try_reserve_exact(source.heights().len())
            .map_err(|_| invalid("笔刷高度分配失败"))?;
        values.extend_from_slice(source.heights());
        for (point, rect) in self.points.iter().zip(rectangles) {
            kernel::stamp(&mut values, source, size, *point, rect, self)?;
        }
        let mut changed_samples = 0;
        let mut bounds: Option<[u32; 4]> = None;
        for (i, (old, new)) in source.heights().iter().zip(&values).enumerate() {
            if old.to_bits() == new.to_bits() {
                continue;
            }
            changed_samples += 1;
            let x = i as u32 % source.width();
            let z = i as u32 / source.width();
            bounds = Some(bounds.map_or([x, z, x, z], |r| {
                [r[0].min(x), r[1].min(z), r[2].max(x), r[3].max(z)]
            }));
        }
        let payload = if changed_samples == 0 {
            source.clone()
        } else {
            HeightfieldPayload::from_heights(
                source.width(),
                source.height(),
                values.into(),
                limits,
            )?
        };
        Ok(HeightfieldBrushResult {
            payload,
            changed_samples,
            bounds,
        })
    }

    fn validate(&self, size: [f32; 3]) -> XorResult<()> {
        if self.version != 1 || self.points.is_empty() || self.points.len() > 256 {
            return Err(invalid("笔刷版本须为 1，stroke 点数须在 1..256"));
        }
        match (self.mode, self.target_m) {
            (HeightfieldBrushMode::Level, Some(target)) if target.is_finite() => {}
            (HeightfieldBrushMode::Level, _) => return Err(invalid("定标高须指定有限 target_m")),
            (_, Some(_)) => return Err(invalid("仅定标高模式允许 target_m")),
            (_, None) => {}
        }
        if size.iter().any(|v| !v.is_finite() || *v <= 0.)
            || !self.radius_m.is_finite()
            || self.radius_m <= 0.
            || !self.strength.is_finite()
            || self.strength < 0.
            || (matches!(
                self.mode,
                HeightfieldBrushMode::Smooth | HeightfieldBrushMode::Level
            ) && self.strength > 1.)
        {
            return Err(invalid(
                "笔刷尺寸、半径或强度无效；平滑与定标高比例须在 0..1",
            ));
        }
        if self.points.iter().any(|p| {
            p.iter().enumerate().any(|(axis, v)| {
                !v.is_finite() || f64::from(*v).abs() > f64::from(size[axis * 2]) * 0.5
            })
        }) {
            return Err(invalid("笔刷中心必须位于实际地形局部 XZ 范围内"));
        }
        Ok(())
    }
}
