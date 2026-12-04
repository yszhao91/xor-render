//! 连续LE差值bank；长度/finite全部借用预检后才构造大Vec。
use super::*;
const MAGIC: &[u8; 8] = b"XORMOR01";

/// 借用计划持原wire，不复制差值；Runtime复用同一解码权威。
pub struct ModelMorphTargetsReadPlan<'a> {
    data: &'a [u8],
    vertices: usize,
    targets: usize,
    working: u64,
}
impl ModelMorphTargetsReadPlan<'_> {
    /// 原target序号数量。
    pub fn target_count(&self) -> usize {
        self.targets
    }
    /// 与每通道配对的完成后顶点数量。
    pub fn vertex_count(&self) -> usize {
        self.vertices
    }
    /// typed目录/通道逻辑容量，非wire长度或RSS。
    pub fn decoded_bytes(&self) -> u64 {
        self.working
    }
    /// 所有边界通过后一次构造；不另解读动画/节点目录。
    pub fn into_targets(self) -> XorResult<Vec<ModelMorphTarget>> {
        let mut offset = 16;
        let mut targets = Vec::new();
        targets
            .try_reserve_exact(self.targets)
            .map_err(source::io_error)?;
        for _ in 0..self.targets {
            let flags = word(self.data, offset);
            offset += 4;
            let mut channels = [Vec::new(), Vec::new(), Vec::new()];
            for (bit, values) in channels.iter_mut().enumerate() {
                if flags & (1 << bit) != 0 {
                    values
                        .try_reserve_exact(self.vertices)
                        .map_err(source::io_error)?;
                    for _ in 0..self.vertices {
                        values.push(core::array::from_fn(|axis| {
                            f32::from_bits(word(self.data, offset + axis * 4))
                        }));
                        offset += 12;
                    }
                }
            }
            let [positions, normals, tangents] = channels;
            targets.push(ModelMorphTarget {
                positions,
                normals,
                tangents,
            });
        }
        Ok(targets)
    }
}

fn word(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().expect("借用预检范围"))
}
/// 同count/连续bank/原额度借用校验；坏载荷不能先分配大量顶点。
pub fn plan_model_morph_targets(
    data: &[u8],
    limits: ModelImportLimits,
) -> XorResult<ModelMorphTargetsReadPlan<'_>> {
    if data.len() < 16 || &data[..8] != MAGIC || data.len() as u64 > limits.max_output_bytes {
        return Err(XorError::message("morph bank头/额度无效"));
    }
    let targets = word(data, 8) as usize;
    let vertices = word(data, 12) as usize;
    if targets == 0 || targets > MODEL_MORPH_TARGET_LIMIT || vertices == 0 {
        return Err(XorError::message("morph bank目录数量无效"));
    }
    let mut offset = 16usize;
    let mut working = (targets as u64) * std::mem::size_of::<ModelMorphTarget>() as u64;
    for _ in 0..targets {
        let flags = data
            .get(offset..offset + 4)
            .map(|p| u32::from_le_bytes(p.try_into().expect("4B")))
            .ok_or_else(|| XorError::message("morph flags截断"))?;
        offset += 4;
        if flags == 0 || flags & !7 != 0 {
            return Err(XorError::message("morph flags无效"));
        }
        let bytes = vertices
            .checked_mul(12)
            .and_then(|n| n.checked_mul(flags.count_ones() as usize))
            .ok_or_else(source::budget_error)?;
        let end = offset.checked_add(bytes).ok_or_else(source::budget_error)?;
        let bank = data
            .get(offset..end)
            .ok_or_else(|| XorError::message("morph差值截断"))?;
        if bank
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| !f32::from_bits(u32::from_le_bytes(*p)).is_finite())
        {
            return Err(XorError::message("morph差值非有限"));
        }
        working = working
            .checked_add(bytes as u64)
            .ok_or_else(source::budget_error)?;
        offset = end;
    }
    if offset != data.len()
        || working
            .checked_add(data.len() as u64)
            .is_none_or(|n| n > limits.max_working_bytes)
    {
        return Err(source::budget_error());
    }
    Ok(ModelMorphTargetsReadPlan {
        data,
        vertices,
        targets,
        working,
    })
}

/// 精确长度，空目录不应造bank；旧模型不携新字段。
pub fn encoded_model_morph_targets_byte_len(
    targets: &[ModelMorphTarget],
    vertices: usize,
    limits: ModelImportLimits,
) -> XorResult<u64> {
    validate_model_morph_targets(targets, vertices)?;
    if targets.is_empty() {
        return Err(XorError::message("空morph不编码bank"));
    }
    let size = targets.iter().try_fold(16u64, |n, t| {
        [&t.positions, &t.normals, &t.tangents]
            .into_iter()
            .try_fold(
                n.checked_add(4).ok_or_else(source::budget_error)?,
                |n, v| {
                    (v.len() as u64)
                        .checked_mul(12)
                        .and_then(|b| n.checked_add(b))
                        .ok_or_else(source::budget_error)
                },
            )
    })?;
    if size > limits.max_output_bytes
        || size
            .checked_add(model_morph_targets_working_bytes(targets)?)
            .is_none_or(|n| n > limits.max_working_bytes)
    {
        return Err(source::budget_error());
    }
    Ok(size)
}
/// 逐通道直接写最终bank，保留原差值bits。
pub fn encode_model_morph_targets(
    targets: &[ModelMorphTarget],
    vertices: usize,
    limits: ModelImportLimits,
) -> XorResult<Vec<u8>> {
    let size = encoded_model_morph_targets_byte_len(targets, vertices, limits)?;
    let mut data = Vec::new();
    data.try_reserve_exact(usize::try_from(size).map_err(source::io_error)?)
        .map_err(source::io_error)?;
    append(targets, vertices, &mut data)?;
    Ok(data)
}
/// 只在借用完整预检后解码，不接受尾随或未知flags。
pub fn decode_model_morph_targets(
    data: &[u8],
    limits: ModelImportLimits,
) -> XorResult<Vec<ModelMorphTarget>> {
    plan_model_morph_targets(data, limits)?.into_targets()
}

/// 主模型直接追加银行，避免同时创建完整临时差值副本。
pub(in crate::importers::model_importer) fn append(
    targets: &[ModelMorphTarget],
    vertices: usize,
    out: &mut Vec<u8>,
) -> XorResult<()> {
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(targets.len() as u32).to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(vertices)
            .map_err(source::io_error)?
            .to_le_bytes(),
    );
    for t in targets {
        let channels = [&t.positions, &t.normals, &t.tangents];
        let flags = channels
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, v)| n | (u32::from(!v.is_empty()) << i));
        out.extend_from_slice(&flags.to_le_bytes());
        for values in channels {
            for value in values.iter().flatten() {
                out.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
    }
    Ok(())
}
