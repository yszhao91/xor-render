//! 原时间与输出字节逐值验证，cubic三元素保留，不创建大型keys Vec。
use super::*;
pub(in crate::importers::model_importer) fn read<'a>(
    r: &mut Reader<'a>,
    scene: &ModelDynamicScene,
    records: &mut u64,
    limits: ModelImportLimits,
    morph: bool,
) -> XorResult<BorrowedClip<'a>> {
    let source = r.u32()?;
    let name_len = r.u32()?;
    let name = std::str::from_utf8(r.take(name_len as usize)?).map_err(source::io_error)?;
    let sc = r.u32()?;
    let cc = r.u32()?;
    *records = records
        .checked_add(u64::from(sc) + u64::from(cc))
        .ok_or_else(source::budget_error)?;
    if *records > u64::from(limits.max_records)
        || name_len as u64 > limits.max_json_bytes
        || cc == 0
    {
        return Err(source::budget_error());
    }
    let minimum = u64::from(sc)
        .checked_mul(16)
        .and_then(|n| u64::from(cc).checked_mul(12).and_then(|b| n.checked_add(b)))
        .ok_or_else(source::budget_error)?;
    if minimum > (r.data.len() - r.offset) as u64 {
        return Err(source::budget_error());
    }
    let mut samplers = reader::reserved(sc as usize)?;
    let mut sources = BTreeSet::new();
    for _ in 0..sc {
        let source = r.u32()?;
        let tag = r.take(4)?;
        let interpolation = match tag[0] {
            0 => ModelAnimationInterpolation::Step,
            1 => ModelAnimationInterpolation::Linear,
            2 => ModelAnimationInterpolation::CubicSpline,
            _ => return Err(XorError::message("animation interpolation tag错误")),
        };
        let shape = tag[1];
        if !(matches!(shape, 3 | 4) || morph && shape == 1)
            || tag[2..] != [0, 0]
            || !sources.insert(source)
        {
            return Err(XorError::message("animation shape/reserved/source错误"));
        }
        let count = r.u32()?;
        let output = r.u32()?;
        let multiplier = if interpolation == ModelAnimationInterpolation::CubicSpline {
            3
        } else {
            1
        };
        let expected = count
            .checked_mul(multiplier)
            .ok_or_else(source::budget_error)?;
        if count == 0
            || (if shape == 1 {
                output == 0 || !output.is_multiple_of(expected)
            } else {
                expected != output
            })
        {
            return Err(XorError::message("animation key/output数量错误"));
        }
        let times = r.array(count, 4)?;
        let values = r.array(output, shape as usize * 4)?;
        for i in 0..count as usize {
            let t = float(times, i);
            if !t.is_finite() || t < 0. || i > 0 && float(times, i - 1) >= t {
                return Err(XorError::message("animation时间非法"));
            }
        }
        if values
            .as_chunks::<4>()
            .0
            .iter()
            .any(|v| !f32::from_bits(u32::from_le_bytes(*v)).is_finite())
        {
            return Err(XorError::message("animation value非有限"));
        }
        samplers.push(BorrowedSampler {
            source,
            interpolation,
            shape,
            times,
            values,
        });
    }
    let mut channels = reader::reserved(cc as usize)?;
    let mut used = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for _ in 0..cc {
        let node = r.u32()?;
        let sampler = r.u32()?;
        let target = r.u32()?;
        let n = scene
            .nodes
            .get(node as usize)
            .ok_or_else(|| XorError::message("animation node越界"))?;
        let s = samplers
            .get(sampler as usize)
            .ok_or_else(|| XorError::message("animation sampler越界"))?;
        if (target != 3 && matches!(n.local, ModelNodeTransform::Matrix(_)))
            || !paths.insert((node, target))
        {
            return Err(XorError::message("matrix animation或重复node/path"));
        }
        let target = match target {
            0 if s.shape == 3 => ModelAnimationTarget::Translation,
            2 if s.shape == 3 => ModelAnimationTarget::Scale,
            1 if s.shape == 4 => {
                for (i, row) in s.values.as_chunks::<16>().0.iter().enumerate() {
                    if s.interpolation != ModelAnimationInterpolation::CubicSpline || i % 3 == 1 {
                        validation::quaternion(&core::array::from_fn(|j| float(row, j)))?;
                    }
                }
                ModelAnimationTarget::Rotation
            }
            3 if morph && s.shape == 1 && !n.morph_weights.is_empty() => {
                let factor = if s.interpolation == ModelAnimationInterpolation::CubicSpline {
                    3
                } else {
                    1
                };
                let expected = (s.times.len() / 4)
                    .checked_mul(factor)
                    .and_then(|v| v.checked_mul(n.morph_weights.len()))
                    .ok_or_else(source::budget_error)?;
                if s.values.len() / 4 != expected {
                    return Err(XorError::message("weights曲线与节点目标数不符"));
                }
                ModelAnimationTarget::Weights
            }
            _ => return Err(XorError::message("animation target/shape错误")),
        };
        used.insert(sampler);
        channels.push(ModelAnimationChannel {
            node,
            sampler,
            target,
        });
    }
    if used.len() != samplers.len() {
        return Err(XorError::message("animation存在未使用sampler"));
    }
    Ok(BorrowedClip {
        source,
        name,
        samplers,
        channels,
    })
}
