//! 完整STEP/LINEAR/CUBIC源键；不在冷Cook把动画采样成另一条权威。
use super::*;
pub(super) fn load(
    document: &gltf::Document,
    nodes: &[ModelDynamicNode],
    directory: &BTreeMap<u32, u32>,
    buffers: &[gltf::buffer::Data],
) -> XorResult<Vec<ModelAnimationClip>> {
    let mut clips = Vec::new();
    for animation in document.animations() {
        let channels = animation
            .channels()
            .filter(|c| directory.contains_key(&(c.target().node().index() as u32)))
            .collect::<Vec<_>>();
        if channels.is_empty() {
            continue;
        }
        let used = channels
            .iter()
            .map(|c| c.sampler().index())
            .collect::<BTreeSet<_>>();
        let mut sampler_directory = BTreeMap::new();
        let mut samplers = Vec::with_capacity(used.len());
        for sampler in animation.samplers().filter(|s| used.contains(&s.index())) {
            let channel = channels
                .iter()
                .find(|c| c.sampler().index() == sampler.index())
                .expect("实际使用sampler");
            let output = sampler.output();
            use gltf::accessor::{DataType, Dimensions};
            let rotation = channel.target().property() == gltf::animation::Property::Rotation;
            let weights =
                channel.target().property() == gltf::animation::Property::MorphTargetWeights;
            let valid = if weights {
                output.dimensions() == Dimensions::Scalar
                    && (output.data_type() == DataType::F32 && !output.normalized()
                        || output.normalized()
                            && matches!(
                                output.data_type(),
                                DataType::I8 | DataType::U8 | DataType::I16 | DataType::U16
                            ))
            } else if rotation {
                output.dimensions() == Dimensions::Vec4
                    && (output.data_type() == DataType::F32 && !output.normalized()
                        || output.normalized()
                            && matches!(
                                output.data_type(),
                                DataType::I8 | DataType::U8 | DataType::I16 | DataType::U16
                            ))
            } else {
                output.dimensions() == Dimensions::Vec3
                    && output.data_type() == DataType::F32
                    && !output.normalized()
            };
            if !valid {
                return Err(XorError::message("动画output类型与target不符"));
            }
            if weights {
                morph::accessors::validate_sparse(&output, buffers)?;
            }
            let reader = channel.reader(|b| buffers.get(b.index()).map(|d| d.0.as_slice()));
            let input = sampler.input();
            if input.data_type() != DataType::F32
                || input.dimensions() != Dimensions::Scalar
                || input.normalized()
                || input.min().is_none()
                || input.max().is_none()
            {
                return Err(XorError::message(
                    "animation时间必须FLOAT SCALAR并具有min/max",
                ));
            }
            let times = reader
                .read_inputs()
                .ok_or_else(|| XorError::message("animation时间读取失败"))?
                .collect::<Vec<_>>();
            for (declared, actual) in [(input.min(), times.first()), (input.max(), times.last())] {
                let declared = declared.and_then(|v| {
                    v.as_array()
                        .filter(|a| a.len() == 1)
                        .and_then(|a| a[0].as_f64())
                });
                if declared
                    .zip(actual)
                    .is_none_or(|(v, a)| !v.is_finite() || v as f32 != *a)
                {
                    return Err(XorError::message("动画时间min/max与实际键不符"));
                }
            }
            let interpolation = match sampler.interpolation() {
                gltf::animation::Interpolation::Step => ModelAnimationInterpolation::Step,
                gltf::animation::Interpolation::Linear => ModelAnimationInterpolation::Linear,
                gltf::animation::Interpolation::CubicSpline => {
                    ModelAnimationInterpolation::CubicSpline
                }
            };
            let values = match reader
                .read_outputs()
                .ok_or_else(|| XorError::message("animation输出读取失败"))?
            {
                gltf::animation::util::ReadOutputs::Translations(v)
                | gltf::animation::util::ReadOutputs::Scales(v) => {
                    ModelAnimationValues::Vec3(v.collect())
                }
                gltf::animation::util::ReadOutputs::Rotations(v) => {
                    ModelAnimationValues::Vec4(v.into_f32().collect())
                }
                gltf::animation::util::ReadOutputs::MorphTargetWeights(v) => {
                    ModelAnimationValues::Scalars(v.into_f32().collect())
                }
            };
            sampler_directory.insert(sampler.index(), samplers.len() as u32);
            samplers.push(ModelAnimationSampler {
                source_index: sampler.index() as u32,
                interpolation,
                times,
                values,
            });
        }
        let mut output = Vec::with_capacity(channels.len());
        for channel in channels {
            let node = directory[&(channel.target().node().index() as u32)];
            if channel.target().property() != gltf::animation::Property::MorphTargetWeights
                && matches!(nodes[node as usize].local, ModelNodeTransform::Matrix(_))
            {
                return Err(XorError::message("matrix节点不能被TRS animation指定"));
            }
            let target = match channel.target().property() {
                gltf::animation::Property::Translation => ModelAnimationTarget::Translation,
                gltf::animation::Property::Rotation => ModelAnimationTarget::Rotation,
                gltf::animation::Property::Scale => ModelAnimationTarget::Scale,
                gltf::animation::Property::MorphTargetWeights => ModelAnimationTarget::Weights,
            };
            output.push(ModelAnimationChannel {
                node,
                sampler: sampler_directory[&channel.sampler().index()],
                target,
            });
        }
        clips.push(ModelAnimationClip {
            source_index: animation.index() as u32,
            name: animation.name().unwrap_or("").into(),
            samplers,
            channels: output,
        });
    }
    Ok(clips)
}
