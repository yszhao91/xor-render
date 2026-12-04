//! 精确floatbits及列主matrix写入，直接追加主输出不复制完整动态bank。
use super::*;
pub(in crate::importers::model_importer) fn byte_len(scene: &ModelDynamicScene) -> XorResult<u64> {
    let mut n = 24u64;
    let morph = has_morph(scene);
    for node in &scene.nodes {
        n = add(
            n,
            12 + match node.local {
                ModelNodeTransform::Matrix(_) => 128,
                ModelNodeTransform::Trs { .. } => 40,
            },
        )?;
    }
    if morph {
        for node in &scene.nodes {
            n = add(n, add(4, mul(node.morph_weights.len(), 4)?)?)?;
        }
    }
    for skin in &scene.skins {
        n = add(n, add(8, mul(skin.joints.len(), 132)?)?)?;
    }
    for clip in &scene.clips {
        n = add(n, add(16, clip.name.len() as u64)?)?;
        n = add(n, mul(clip.channels.len(), 12)?)?;
        for sampler in &clip.samplers {
            let values = match &sampler.values {
                ModelAnimationValues::Scalars(v) => mul(v.len(), 4)?,
                ModelAnimationValues::Vec3(v) => mul(v.len(), 12)?,
                ModelAnimationValues::Vec4(v) => mul(v.len(), 16)?,
            };
            n = add(n, add(16, add(mul(sampler.times.len(), 4)?, values)?)?)?;
        }
    }
    Ok(n)
}
fn mul(count: usize, stride: u64) -> XorResult<u64> {
    (count as u64)
        .checked_mul(stride)
        .ok_or_else(source::budget_error)
}
fn add(a: u64, b: u64) -> XorResult<u64> {
    a.checked_add(b).ok_or_else(source::budget_error)
}
fn u32_(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn count(out: &mut Vec<u8>, value: usize) -> XorResult<()> {
    u32_(out, u32::try_from(value).map_err(source::io_error)?);
    Ok(())
}
fn f32_(out: &mut Vec<u8>, values: impl IntoIterator<Item = f32>) {
    for value in values {
        u32_(out, value.to_bits());
    }
}
pub(in crate::importers::model_importer) fn append(
    scene: &ModelDynamicScene,
    out: &mut Vec<u8>,
) -> XorResult<()> {
    out.extend_from_slice(if has_morph(scene) { MORPH_MAGIC } else { MAGIC });
    f32_(out, [scene.import_scale]);
    count(out, scene.nodes.len())?;
    count(out, scene.skins.len())?;
    count(out, scene.clips.len())?;
    let morph = has_morph(scene);
    for node in &scene.nodes {
        u32_(out, node.source_index);
        u32_(out, node.parent.unwrap_or(u32::MAX));
        match &node.local {
            ModelNodeTransform::Matrix(m) => {
                out.extend_from_slice(&[0, 0, 0, 0]);
                for value in m.iter().flatten() {
                    out.extend_from_slice(&value.to_bits().to_le_bytes());
                }
            }
            ModelNodeTransform::Trs {
                translation,
                rotation,
                scale,
            } => {
                out.extend_from_slice(&[1, 0, 0, 0]);
                f32_(
                    out,
                    translation.iter().chain(rotation).chain(scale).copied(),
                );
            }
        }
    }
    if morph {
        for node in &scene.nodes {
            count(out, node.morph_weights.len())?;
            f32_(out, node.morph_weights.iter().copied());
        }
    }
    for skin in &scene.skins {
        u32_(out, skin.source_index);
        count(out, skin.joints.len())?;
        for joint in &skin.joints {
            u32_(out, *joint);
        }
        for value in skin.inverse_bind_matrices.iter().flatten().flatten() {
            out.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }
    for clip in &scene.clips {
        u32_(out, clip.source_index);
        count(out, clip.name.len())?;
        out.extend_from_slice(clip.name.as_bytes());
        count(out, clip.samplers.len())?;
        count(out, clip.channels.len())?;
        for sampler in &clip.samplers {
            u32_(out, sampler.source_index);
            let interpolation = match sampler.interpolation {
                ModelAnimationInterpolation::Step => 0,
                ModelAnimationInterpolation::Linear => 1,
                ModelAnimationInterpolation::CubicSpline => 2,
            };
            let (shape, count_values) = match &sampler.values {
                ModelAnimationValues::Scalars(v) => (1, v.len()),
                ModelAnimationValues::Vec3(v) => (3, v.len()),
                ModelAnimationValues::Vec4(v) => (4, v.len()),
            };
            out.extend_from_slice(&[interpolation, shape, 0, 0]);
            count(out, sampler.times.len())?;
            count(out, count_values)?;
            f32_(out, sampler.times.iter().copied());
            match &sampler.values {
                ModelAnimationValues::Scalars(v) => f32_(out, v.iter().copied()),
                ModelAnimationValues::Vec3(v) => f32_(out, v.iter().flatten().copied()),
                ModelAnimationValues::Vec4(v) => f32_(out, v.iter().flatten().copied()),
            }
        }
        for c in &clip.channels {
            u32_(out, c.node);
            u32_(out, c.sampler);
            u32_(
                out,
                match c.target {
                    ModelAnimationTarget::Translation => 0,
                    ModelAnimationTarget::Rotation => 1,
                    ModelAnimationTarget::Scale => 2,
                    ModelAnimationTarget::Weights => 3,
                },
            );
        }
    }
    Ok(())
}
