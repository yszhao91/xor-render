//! 大型动画/IBM解码前先核实际形状与联合工作费用。
use super::*;
pub(in crate::importers::model_importer) fn preflight(
    document: &gltf::Document,
    selection: &scene::Selection,
    limits: ModelImportLimits,
    source_live: u64,
) -> XorResult<u64> {
    let mut bytes = std::mem::size_of::<ModelDynamicScene>() as u64
        + selection.nodes.len() as u64 * (std::mem::size_of::<ModelDynamicNode>() as u64 + 64);
    let mut records = selection.nodes.len() as u64;
    for node in document
        .nodes()
        .filter(|n| selection.nodes.contains(&n.index()))
    {
        let count = node.mesh().map_or(0, |m| {
            m.primitives()
                .map(|p| p.morph_targets().len())
                .max()
                .unwrap_or(0)
        });
        if count > MODEL_MORPH_TARGET_LIMIT {
            return Err(XorError::message("morph首用域最多64目标"));
        }
        bytes = bytes
            .checked_add(count as u64 * 4)
            .ok_or_else(source::budget_error)?;
    }
    let used = document
        .nodes()
        .filter(|n| selection.nodes.contains(&n.index()))
        .filter_map(|n| n.skin().map(|s| s.index()))
        .collect::<BTreeSet<_>>();
    for skin in document.skins().filter(|s| used.contains(&s.index())) {
        let count = skin.joints().len() as u64;
        records = records
            .checked_add(1 + count)
            .ok_or_else(source::budget_error)?;
        bytes = bytes
            .checked_add(std::mem::size_of::<ModelSkin>() as u64 + 32)
            .and_then(|n| count.checked_mul(132).and_then(|c| n.checked_add(c)))
            .ok_or_else(source::budget_error)?;
    }
    for clip in document.animations() {
        let used = clip
            .channels()
            .filter(|c| selection.nodes.contains(&c.target().node().index()))
            .map(|c| c.sampler().index())
            .collect::<BTreeSet<_>>();
        if used.is_empty() {
            continue;
        }
        let channels = clip
            .channels()
            .filter(|c| selection.nodes.contains(&c.target().node().index()))
            .count() as u64;
        records = records
            .checked_add(1 + channels + used.len() as u64)
            .ok_or_else(source::budget_error)?;
        bytes = bytes
            .checked_add(
                std::mem::size_of::<ModelAnimationClip>() as u64
                    + clip.name().map_or(0, |s| s.len()) as u64
                    + channels * 44,
            )
            .ok_or_else(source::budget_error)?;
        for sampler in clip.samplers().filter(|s| used.contains(&s.index())) {
            let multiplier =
                if sampler.interpolation() == gltf::animation::Interpolation::CubicSpline {
                    3
                } else {
                    1
                };
            let input = sampler.input();
            let output = sampler.output();
            let count = if output.dimensions() == gltf::accessor::Dimensions::Scalar {
                let channel = clip
                    .channels()
                    .find(|c| {
                        c.sampler().index() == sampler.index()
                            && selection.nodes.contains(&c.target().node().index())
                    })
                    .expect("同used目录");
                if channel.target().property() != gltf::animation::Property::MorphTargetWeights {
                    return Err(XorError::message("SCALAR动画只允许morph权重"));
                }
                channel.target().node().mesh().map_or(0, |m| {
                    m.primitives()
                        .map(|p| p.morph_targets().len())
                        .max()
                        .unwrap_or(0)
                })
            } else {
                1
            };
            if input
                .count()
                .checked_mul(multiplier)
                .and_then(|n| n.checked_mul(count))
                != Some(output.count())
            {
                return Err(XorError::message("动画output数量与时间/interpolation不符"));
            }
            let size = match output.dimensions() {
                gltf::accessor::Dimensions::Scalar => 4,
                gltf::accessor::Dimensions::Vec3 => 12,
                gltf::accessor::Dimensions::Vec4 => 16,
                _ => return Err(XorError::message("animation output只接受Vec3/Vec4")),
            };
            bytes = bytes
                .checked_add(input.count() as u64 * 4)
                .and_then(|b| b.checked_add(output.count() as u64 * size))
                .and_then(|b| b.checked_add(std::mem::size_of::<ModelAnimationSampler>() as u64))
                .ok_or_else(source::budget_error)?;
        }
    }
    // source、原typed输出、后续wire与borrowed验证目录同时在场；调用方仍联合几何/图片。
    if records > u64::from(limits.max_records)
        || bytes
            .checked_add(source_live)
            .ok_or_else(source::budget_error)?
            > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    Ok(bytes)
}

/// 皮肤原行、flat角点、30word去重键及最终行同时live，先于任何weight Vec。
pub(in crate::importers::model_importer) fn skin_preflight(
    input: &gltf::Primitive<'_>,
    joints: usize,
    limits: ModelImportLimits,
    used: &mut u64,
) -> XorResult<()> {
    let vertices = input
        .get(&gltf::Semantic::Positions)
        .ok_or_else(|| XorError::message("skin缺POSITION"))?
        .count() as u64;
    let indices = input.indices().map_or(vertices, |a| a.count() as u64);
    let corners = match input.mode() {
        gltf::mesh::Mode::Triangles => indices,
        _ => indices
            .saturating_sub(2)
            .checked_mul(3)
            .ok_or_else(source::budget_error)?,
    };
    let bytes = vertices
        .checked_mul(132)
        .and_then(|n| corners.checked_mul(160).and_then(|c| n.checked_add(c)))
        .and_then(|n| {
            n.checked_add(
                joints as u64 * 2 * std::mem::size_of::<Option<ModelJointBounds>>() as u64,
            )
        })
        .ok_or_else(source::budget_error)?;
    *used = used.checked_add(bytes).ok_or_else(source::budget_error)?;
    if *used > limits.max_working_bytes {
        return Err(source::budget_error());
    }
    Ok(())
}
