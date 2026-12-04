//! 一个有界stroke生成新控制源；UV及米制跨度由原TerrainDomain提供，不存第二TRS。
use super::{limits::invalid, TerrainControlLimits, TerrainControlPayload};
use serde::{Deserialize, Serialize};
use xor_base::XorResult;
mod kernel;
mod quantize;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerrainControlBrushMode {
    Paint,
    Erase,
    Smooth,
}
/// Paint将目标层比例/覆盖率混入；Erase回到自动；Smooth共同平滑预乘RGB与A。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainControlBrushRecipe {
    pub version: u32,
    pub mode: TerrainControlBrushMode,
    pub points_uv: Vec<[f32; 2]>,
    pub radius_m: f32,
    pub strength: f32,
    /// 按材质声明的三层顺序；Paint按非负比例的正和显式归一，不猜层名字。
    pub weights: [f32; 3],
    pub coverage: f32,
}
#[derive(Debug)]
pub struct TerrainControlBrushResult {
    pub payload: TerrainControlPayload,
    pub changed_samples: u32,
    /// 实际差异的含端点[xmin,zmin,xmax,zmax]；无变化不创建新资产。
    pub bounds: Option<[u32; 4]>,
}
/// 输入是共同Domain的UV及X/Z物理跨度，仅在这里按半径换算样本网格范围。
pub fn brush_control(
    source: &TerrainControlPayload,
    span_m: [f32; 2],
    recipe: &TerrainControlBrushRecipe,
    limits: TerrainControlLimits,
) -> XorResult<TerrainControlBrushResult> {
    recipe.validate(span_m)?;
    limits.checked(source.width(), source.height(), 1, 0)?;
    if recipe.strength == 0. {
        return Ok(TerrainControlBrushResult {
            payload: source.clone(),
            changed_samples: 0,
            bounds: None,
        });
    }
    // 源、目标Vec、Arc转换及最大平滑halo同时计入，矩形目录也不漏计。
    let directory_bytes = recipe.points_uv.len() as u64 * std::mem::size_of::<[u32; 4]>() as u64;
    limits.checked(source.width(), source.height(), 4, directory_bytes)?;
    let rectangles = recipe
        .points_uv
        .iter()
        .map(|point| kernel::rectangle(source, span_m, *point, recipe.radius_m))
        .collect::<Vec<_>>();
    let mut visits = 0_u64;
    for rect in &rectangles {
        let area = kernel::area(*rect);
        let cost = if recipe.mode == TerrainControlBrushMode::Smooth {
            area.checked_mul(10)
                .and_then(|n| n.checked_add(kernel::area(kernel::halo(source, *rect))))
        } else {
            Some(area)
        };
        visits = cost
            .and_then(|n| visits.checked_add(n))
            .ok_or_else(|| invalid("笔刷访问计量溢出"))?;
    }
    if visits > limits.max_sample_visits {
        return Err(invalid("单次控制笔刷访问超过额度，请减少点数或半径"));
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(source.rgba().len())
        .map_err(|_| invalid("笔刷目标分配失败"))?;
    values.extend_from_slice(source.rgba());
    for (point, rect) in recipe.points_uv.iter().zip(rectangles) {
        kernel::stamp(&mut values, source, span_m, *point, rect, recipe)?;
    }
    let mut changed_samples = 0_u32;
    let mut bounds: Option<[u32; 4]> = None;
    for (i, (old, new)) in source
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(values.as_chunks::<4>().0)
        .enumerate()
    {
        if old == new {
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
        TerrainControlPayload::from_rgba(source.width(), source.height(), values.into(), limits)?
    };
    Ok(TerrainControlBrushResult {
        payload,
        changed_samples,
        bounds,
    })
}
impl TerrainControlBrushRecipe {
    /// 校验原笔刷配方与米制跨度；后台冻结输入和实际执行共用相同有界合同。
    pub fn validate(&self, span_m: [f32; 2]) -> XorResult<()> {
        if self.version != 1 || self.points_uv.is_empty() || self.points_uv.len() > 256 {
            return Err(invalid("笔刷版本须为1，stroke点数须在1..256"));
        }
        if span_m.iter().any(|v| !v.is_finite() || *v <= 0.)
            || !self.radius_m.is_finite()
            || self.radius_m <= 0.
            || !self.strength.is_finite()
            || !(0.0..=1.0).contains(&self.strength)
            || !self.coverage.is_finite()
            || !(0.0..=1.0).contains(&self.coverage)
            || self
                .weights
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || self
                .points_uv
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(invalid("笔刷UV、物理跨度、半径、强度或目标权重/覆盖率无效"));
        }
        if self.mode == TerrainControlBrushMode::Paint && self.weights.iter().all(|v| *v == 0.) {
            return Err(invalid("Paint目标层比例总和必须为正"));
        }
        Ok(())
    }
}
