//! 单演员原差值银行和冷支持盒；GPU读实际target顺序，热bounds只扫64个盒。
use super::{budget::invalid, pose::DerivedPose};
use crate::{canvas_wgpu::CanvasRenderError, production::RenderMeshAnimation};
use std::sync::Arc;
use xor_asset::{ModelDynamicScene, ModelJointBounds};
pub(in crate::canvas_wgpu::scene) struct MorphSource {
    pub data: Option<Arc<[u32]>>,
    pub headers: Vec<u32>,
    pub bounds: Vec<Vec<ModelJointBounds>>,
    pub directions: Vec<Vec<f32>>,
}
pub(super) fn validate_weights(
    source: &ModelDynamicScene,
    weights: &[Vec<f32>],
) -> Result<(), CanvasRenderError> {
    if weights.len() != source.nodes.len()
        || weights
            .iter()
            .zip(&source.nodes)
            .any(|(w, n)| w.len() != n.morph_weights.len() || w.iter().any(|v| !v.is_finite()))
    {
        return Err(invalid("morph权重与完整节点目录不符或非有限"));
    }
    Ok(())
}
pub(super) fn prepare(
    animation: &RenderMeshAnimation,
    pose: &DerivedPose,
    limit: u64,
) -> Result<MorphSource, CanvasRenderError> {
    let count = animation
        .primitives
        .iter()
        .try_fold(0usize, |n, p| {
            if p.morph_targets.is_empty() {
                Some(n)
            } else {
                p.morph_targets
                    .len()
                    .checked_mul(p.vertex_count as usize)
                    .and_then(|v| v.checked_mul(12))
                    .and_then(|v| v.checked_add(4))
                    .and_then(|v| n.checked_add(v))
            }
        })
        .ok_or_else(|| invalid("morph实际银行大小溢出"))?;
    let boxes = animation
        .primitives
        .iter()
        .try_fold(0u64, |n, p| n.checked_add(p.morph_targets.len() as u64))
        .ok_or_else(|| invalid("morph冷支持盒数量溢出"))?;
    let peak = (count as u64)
        .checked_mul(8)
        .and_then(|v| boxes.checked_mul(28).and_then(|b| v.checked_add(b)))
        .and_then(|v| {
            (animation.primitives.len() as u64)
                .checked_mul(4 + 2 * core::mem::size_of::<Vec<f32>>() as u64)
                .and_then(|b| v.checked_add(b))
        })
        .ok_or_else(|| invalid("morph冷银行峰值溢出"))?;
    if peak > limit || count > u32::MAX as usize {
        return Err(invalid("morph冷银行超过原几何准备额度"));
    }
    let mut data = Vec::new();
    data.try_reserve_exact(count)
        .map_err(|_| invalid("morph冷银行分配失败"))?;
    let mut headers = Vec::new();
    let mut bounds = Vec::new();
    let mut directions = Vec::new();
    headers
        .try_reserve_exact(animation.primitives.len())
        .map_err(|_| invalid("morph头目录分配失败"))?;
    bounds
        .try_reserve_exact(animation.primitives.len())
        .map_err(|_| invalid("morph支持盒目录分配失败"))?;
    directions
        .try_reserve_exact(animation.primitives.len())
        .map_err(|_| invalid("morph方向目录分配失败"))?;
    for p in &animation.primitives {
        if p.morph_targets.is_empty() {
            headers.push(0);
            bounds.push(Vec::new());
            directions.push(Vec::new());
            continue;
        }
        headers.push(data.len() as u32 + 1);
        let first = data.len() as u32 + 4;
        data.extend_from_slice(&[
            p.morph_targets.len() as u32,
            p.vertex_count,
            pose.weight_offsets[p.node as usize],
            first,
        ]);
        let mut boxes = Vec::new();
        let mut peaks = Vec::new();
        boxes
            .try_reserve_exact(p.morph_targets.len())
            .map_err(|_| invalid("morph支持盒分配失败"))?;
        peaks
            .try_reserve_exact(p.morph_targets.len())
            .map_err(|_| invalid("morph方向支持分配失败"))?;
        for t in &p.morph_targets {
            peaks.push(
                t.normals
                    .iter()
                    .chain(&t.tangents)
                    .flatten()
                    .map(|v| v.abs())
                    .fold(0., f32::max),
            );
            let mut lower = [0.; 3];
            let mut upper = [0.; 3];
            for i in 0..p.vertex_count as usize {
                for (channel, values) in [&t.positions, &t.normals, &t.tangents]
                    .into_iter()
                    .enumerate()
                {
                    let value = values.get(i).copied().unwrap_or([0.; 3]);
                    data.extend(value.map(f32::to_bits));
                    data.push(0);
                    if channel == 0 {
                        for ((lo, hi), v) in lower.iter_mut().zip(&mut upper).zip(value) {
                            *lo = f32::min(*lo, v);
                            *hi = f32::max(*hi, v);
                        }
                    }
                }
            }
            boxes.push(ModelJointBounds {
                min: lower,
                max: upper,
            });
        }
        bounds.push(boxes);
        directions.push(peaks);
    }
    Ok(MorphSource {
        data: (!data.is_empty()).then(|| data.into()),
        headers,
        bounds,
        directions,
    })
}
/// 负权重交换端点；f64区间后外向ULP，保证rest支持盒包含所有真实morph顶点。
pub(super) fn expanded(
    bounds: ModelJointBounds,
    targets: &[ModelJointBounds],
    weights: &[f32],
) -> Result<ModelJointBounds, CanvasRenderError> {
    if targets.is_empty() {
        return Ok(bounds);
    }
    if targets.len() != weights.len() {
        return Err(invalid("morph支持盒与权重未配对"));
    }
    let mut lower = bounds.min.map(f64::from);
    let mut upper = bounds.max.map(f64::from);
    let mut magnitude = core::array::from_fn::<_, 3, _>(|i| lower[i].abs().max(upper[i].abs()));
    for (b, w) in targets.iter().zip(weights) {
        for (((lo, hi), magnitude), (a, c)) in lower
            .iter_mut()
            .zip(&mut upper)
            .zip(&mut magnitude)
            .zip(b.min.into_iter().zip(b.max))
        {
            let a = f64::from(a) * f64::from(*w);
            let c = f64::from(c) * f64::from(*w);
            *lo += a.min(c);
            *hi += a.max(c);
            *magnitude += a.abs().max(c.abs());
        }
    }
    // 每目标乘加，最长64项；包含f32差值求和后进入原八影响变换的前向误差。
    let gamma = 256. * f64::from(f32::EPSILON);
    let gamma = gamma / (1. - gamma);
    for ((lo, hi), magnitude) in lower.iter_mut().zip(&mut upper).zip(magnitude) {
        let margin = magnitude * gamma + f64::from(f32::MIN_POSITIVE) * 256.;
        *lo -= margin;
        *hi += margin;
    }
    if lower
        .iter()
        .chain(&upper)
        .any(|v| !v.is_finite() || v.abs() > f64::from(f32::MAX) / 128.)
    {
        return Err(invalid("morph支持盒无法保守表示"));
    }
    Ok(ModelJointBounds {
        min: lower.map(|v| (v as f32).next_down()),
        max: upper.map(|v| (v as f32).next_up()),
    })
}

/// 有限作者值仍可能使f32乘加溢出；先拒绝无法表示的候选而非Shader伪造健康方向。
pub(super) fn validate_directions(peaks: &[f32], weights: &[f32]) -> Result<(), CanvasRenderError> {
    let maximum = peaks
        .iter()
        .zip(weights)
        .fold(1f64, |n, (p, w)| n + f64::from(*p) * f64::from(w.abs()));
    if maximum > f64::from(f32::MAX) / 64. {
        return Err(invalid("morph法线/切线组合超过实际f32表示域"));
    }
    Ok(())
}
