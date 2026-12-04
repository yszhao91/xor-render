//! 动态源的联合容量及数值验证；scale0不沿静态逆矩阵门误拒。
use super::*;
mod clips;
pub(in crate::importers::model_importer) fn working_bytes(
    value: &ModelDynamicScene,
) -> XorResult<u64> {
    let mut bytes = add(
        std::mem::size_of::<ModelDynamicScene>() as u64,
        array(value.nodes.len(), std::mem::size_of::<ModelDynamicNode>())?,
    )?;
    for node in &value.nodes {
        bytes = add(bytes, array(node.morph_weights.len(), 4)?)?;
    }
    for skin in &value.skins {
        bytes = add(
            bytes,
            add(
                std::mem::size_of::<ModelSkin>() as u64,
                array(skin.joints.len(), 132)?,
            )?,
        )?;
    }
    for clip in &value.clips {
        bytes = add(bytes, std::mem::size_of::<ModelAnimationClip>() as u64)?;
        bytes = add(bytes, clip.name.len() as u64)?;
        bytes = add(bytes, array(clip.channels.len(), 12)?)?;
        bytes = add(
            bytes,
            array(
                clip.samplers.len(),
                std::mem::size_of::<ModelAnimationSampler>(),
            )?,
        )?;
        for sampler in &clip.samplers {
            let count = match &sampler.values {
                ModelAnimationValues::Scalars(v) => array(v.len(), 4)?,
                ModelAnimationValues::Vec3(v) => array(v.len(), 12)?,
                ModelAnimationValues::Vec4(v) => array(v.len(), 16)?,
            };
            bytes = add(bytes, add(array(sampler.times.len(), 4)?, count)?)?;
        }
    }
    Ok(bytes)
}
pub(in crate::importers::model_importer) fn validate(
    value: &ModelDynamicScene,
    limits: ModelImportLimits,
) -> XorResult<()> {
    if !value.import_scale.is_finite()
        || value.import_scale == 0.
        || working_bytes(value)? > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    if value
        .clips
        .iter()
        .try_fold(0u64, |n, c| add(n, c.name.len() as u64))?
        > limits.max_json_bytes
    {
        return Err(source::budget_error());
    }
    let mut records =
        value.nodes.len() as u64 + value.skins.len() as u64 + value.clips.len() as u64;
    if records > u64::from(limits.max_records) {
        return Err(source::budget_error());
    }
    let mut sources = BTreeSet::new();
    for (index, node) in value.nodes.iter().enumerate() {
        if !sources.insert(node.source_index) {
            return Err(XorError::message("动态node source重复"));
        }
        if node.morph_weights.len() > MODEL_MORPH_TARGET_LIMIT
            || node.morph_weights.iter().any(|v| !v.is_finite())
        {
            return Err(XorError::message("morph节点默认权重数量/finite无效"));
        }
        local(&node.local)?;
        let mut next = node.parent;
        let mut depth = 0;
        while let Some(parent) = next {
            if parent as usize >= value.nodes.len() || parent as usize == index {
                return Err(XorError::message("动态node父目录越界或cycle"));
            }
            depth += 1;
            if depth > limits.max_node_depth || depth as usize >= value.nodes.len() {
                return Err(source::budget_error());
            }
            next = value.nodes[parent as usize].parent;
        }
    }
    sources.clear();
    for skin in &value.skins {
        records = records
            .checked_add(skin.joints.len() as u64)
            .ok_or_else(source::budget_error)?;
        if records > u64::from(limits.max_records) {
            return Err(source::budget_error());
        }
        if !sources.insert(skin.source_index)
            || skin.joints.is_empty()
            || skin.joints.len() > 65536
            || skin.inverse_bind_matrices.len() != skin.joints.len()
        {
            return Err(XorError::message("skin source/IBM数量错误"));
        }
        let mut unique = BTreeSet::new();
        let mut root = None;
        for (&joint, matrix) in skin.joints.iter().zip(&skin.inverse_bind_matrices) {
            if joint as usize >= value.nodes.len() || !unique.insert(joint) {
                return Err(XorError::message("skin joint目录越界或重复"));
            }
            affine(matrix)?;
            let mut r = joint;
            while let Some(parent) = value.nodes[r as usize].parent {
                r = parent;
            }
            if root.is_some_and(|v| v != r) {
                return Err(XorError::message("skin joints缺同一公共祖先"));
            }
            root = Some(r);
        }
    }
    for clip in &value.clips {
        records = records
            .checked_add(clip.channels.len() as u64 + clip.samplers.len() as u64)
            .ok_or_else(source::budget_error)?;
    }
    if records > u64::from(limits.max_records) {
        return Err(source::budget_error());
    }
    clips::validate(value)
}
pub(super) fn affine(m: &[[f64; 4]; 4]) -> XorResult<()> {
    if m.iter().flatten().any(|v| !v.is_finite())
        || [m[0][3], m[1][3], m[2][3], m[3][3]] != [0., 0., 0., 1.]
    {
        return Err(XorError::message("动态matrix必须有限affine"));
    }
    Ok(())
}
fn local(value: &ModelNodeTransform) -> XorResult<()> {
    match value {
        ModelNodeTransform::Matrix(m) => affine(m),
        ModelNodeTransform::Trs {
            translation,
            rotation,
            scale,
        } => {
            if translation.iter().chain(scale).any(|v| !v.is_finite()) {
                return Err(XorError::message("动态TRS非有限"));
            }
            quaternion(rotation)
        }
    }
}
pub(super) fn quaternion(q: &[f32; 4]) -> XorResult<()> {
    let len = q.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
    if !len.is_finite() || (len - 1.).abs() > 1e-4 {
        return Err(XorError::message("rotation quaternion必须单位有限"));
    }
    Ok(())
}

fn add(a: u64, b: u64) -> XorResult<u64> {
    a.checked_add(b).ok_or_else(source::budget_error)
}
fn array(count: usize, stride: usize) -> XorResult<u64> {
    (count as u64)
        .checked_mul(stride as u64)
        .ok_or_else(source::budget_error)
}
