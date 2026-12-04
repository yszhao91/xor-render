//! 动画键形状与target严格对应；cubic切线不是单位quaternion。
use super::*;
pub(super) fn validate(scene: &ModelDynamicScene) -> XorResult<()> {
    let mut sources = BTreeSet::new();
    for clip in &scene.clips {
        if !sources.insert(clip.source_index) || clip.channels.is_empty() {
            return Err(XorError::message("动画source重复或空channels"));
        }
        let mut paths = BTreeSet::new();
        let mut used = BTreeSet::new();
        let mut sampler_sources = BTreeSet::new();
        for sampler in &clip.samplers {
            if !sampler_sources.insert(sampler.source_index)
                || sampler.times.is_empty()
                || sampler.times.iter().any(|t| !t.is_finite() || *t < 0.)
                || sampler.times.windows(2).any(|p| p[0] >= p[1])
            {
                return Err(XorError::message("动画时间必须非负严格递增"));
            }
            let multiplier = if sampler.interpolation == ModelAnimationInterpolation::CubicSpline {
                3
            } else {
                1
            };
            let expected = sampler
                .times
                .len()
                .checked_mul(multiplier)
                .ok_or_else(source::budget_error)?;
            let valid = match &sampler.values {
                ModelAnimationValues::Scalars(v) => {
                    !v.is_empty()
                        && v.len().is_multiple_of(expected)
                        && v.iter().all(|v| v.is_finite())
                }
                ModelAnimationValues::Vec3(v) => {
                    v.len() == expected && v.iter().flatten().all(|v| v.is_finite())
                }
                ModelAnimationValues::Vec4(v) => {
                    v.len() == expected && v.iter().flatten().all(|v| v.is_finite())
                }
            };
            if !valid {
                return Err(XorError::message("动画输出数量/finite错误"));
            }
        }
        for channel in &clip.channels {
            let node = scene
                .nodes
                .get(channel.node as usize)
                .ok_or_else(|| XorError::message("channel node越界"))?;
            let sampler = clip
                .samplers
                .get(channel.sampler as usize)
                .ok_or_else(|| XorError::message("channel sampler越界"))?;
            let tag = match channel.target {
                ModelAnimationTarget::Translation => 0,
                ModelAnimationTarget::Rotation => 1,
                ModelAnimationTarget::Scale => 2,
                ModelAnimationTarget::Weights => 3,
            };
            if !paths.insert((channel.node, tag))
                || (channel.target != ModelAnimationTarget::Weights
                    && matches!(node.local, ModelNodeTransform::Matrix(_)))
            {
                return Err(XorError::message("重复node/path或matrix被TRS动画指定"));
            }
            used.insert(channel.sampler);
            match (&sampler.values, channel.target) {
                (
                    ModelAnimationValues::Vec3(_),
                    ModelAnimationTarget::Translation | ModelAnimationTarget::Scale,
                ) => {}
                (ModelAnimationValues::Scalars(v), ModelAnimationTarget::Weights) => {
                    let keys = sampler
                        .times
                        .len()
                        .checked_mul(
                            if sampler.interpolation == ModelAnimationInterpolation::CubicSpline {
                                3
                            } else {
                                1
                            },
                        )
                        .and_then(|n| n.checked_mul(node.morph_weights.len()));
                    if node.morph_weights.is_empty() || keys != Some(v.len()) {
                        return Err(XorError::message("morph权重数量与目标节点/键不符"));
                    }
                }
                (ModelAnimationValues::Vec4(v), ModelAnimationTarget::Rotation) => {
                    for (i, q) in v.iter().enumerate() {
                        if sampler.interpolation != ModelAnimationInterpolation::CubicSpline
                            || i % 3 == 1
                        {
                            quaternion(q)?;
                        }
                    }
                }
                _ => return Err(XorError::message("动画target与输出形状不符")),
            }
        }
        if used.len() != clip.samplers.len() {
            return Err(XorError::message("动态载荷含未使用sampler"));
        }
    }
    Ok(())
}
