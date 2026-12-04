//! normalized非负八影响的结果位于各joint支持box变换并集；热帧不遍历顶点。
use super::{budget::invalid, catalog::ActorSource, pose::DerivedPose};
use crate::canvas_wgpu::{CanvasRenderError, scene::bounds::SceneAabb};
pub(super) fn bounds_for(
    source: &ActorSource,
    pose: &DerivedPose,
    selected: Option<usize>,
) -> Result<SceneAabb, CanvasRenderError> {
    let mut lower = [f64::INFINITY; 3];
    let mut upper = [f64::NEG_INFINITY; 3];
    let mut include = |bounds: xor_asset::ModelJointBounds, matrix: [[f32; 4]; 4]| {
        for axis in 0..3 {
            let mut lo = f64::from(matrix[3][axis]);
            let mut hi = lo;
            let mut magnitude = lo.abs();
            for (column, values) in matrix[..3].iter().enumerate() {
                let a = f64::from(values[axis]) * f64::from(bounds.min[column]);
                let b = f64::from(values[axis]) * f64::from(bounds.max[column]);
                lo += a.min(b);
                hi += a.max(b);
                magnitude += a.abs().max(b.abs());
            }
            // 有限f32八影响权重归一、mat混合及4项点积的前向误差，保守gamma128。
            let epsilon = 128. * f64::from(f32::EPSILON);
            let margin = magnitude * epsilon / (1. - epsilon) + f64::from(f32::MIN_POSITIVE) * 128.;
            lower[axis] = lower[axis].min(lo - margin);
            upper[axis] = upper[axis].max(hi + margin);
        }
    };
    for (index, (primitive, rigid)) in source
        .animation
        .primitives
        .iter()
        .zip(&source.rigid_bounds)
        .enumerate()
    {
        if selected.is_some_and(|wanted| wanted != index) {
            continue;
        }
        super::morph::validate_directions(
            &source.morph.directions[index],
            &pose.morph_weights[primitive.node as usize],
        )?;
        if let Some(skin) = &primitive.skin {
            let base = *pose
                .skin_offsets
                .get(skin.skin as usize)
                .ok_or_else(|| invalid("动态bounds skin目录越界"))? as usize;
            for (joint, bounds) in skin.joint_bounds.iter().enumerate() {
                if let Some(bounds) = bounds {
                    include(
                        super::morph::expanded(
                            *bounds,
                            &source.morph.bounds[index],
                            &pose.morph_weights[primitive.node as usize],
                        )?,
                        *pose
                            .palette
                            .get(base + joint)
                            .ok_or_else(|| invalid("动态bounds joint目录越界"))?,
                    );
                }
            }
        } else if let Some(bounds) = rigid {
            include(
                super::morph::expanded(
                    *bounds,
                    &source.morph.bounds[index],
                    &pose.morph_weights[primitive.node as usize],
                )?,
                *pose
                    .palette
                    .get(primitive.node as usize)
                    .ok_or_else(|| invalid("动态bounds node目录越界"))?,
            );
        }
    }
    if lower
        .iter()
        .chain(&upper)
        .any(|v| !v.is_finite() || v.abs() > f64::from(f32::MAX) / 64.)
    {
        return Err(invalid("动态支持box无法保守表示为有限f32"));
    }
    // double→float的外向一ULP包含最后缩窄，不能最近舍入把支持集切掉。
    Ok(SceneAabb {
        minimum: lower.map(|x| (x as f32).next_down()),
        maximum: upper.map(|x| (x as f32).next_up()),
        occlusion_padding: None,
    })
}

pub(super) fn local_bounds(
    source: &ActorSource,
    pose: &DerivedPose,
) -> Result<SceneAabb, CanvasRenderError> {
    bounds_for(source, pose, None)
}
