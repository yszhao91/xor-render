//! decode与缓存统一借用预检；小metadata有界，大bank只借原wire。
use super::*;
mod metadata;
pub(super) struct ModelReadPlan<'a> {
    pub metadata: schema::Metadata,
    pub data: &'a [u8],
    pub dynamic: Option<dynamic::wire::DynamicReadPlan<'a>>,
}
pub(super) fn plan(bytes: &[u8], limits: ModelImportLimits) -> XorResult<ModelReadPlan<'_>> {
    if !bytes.starts_with(MAGIC) {
        return Err(fail(
            "RequiresRecook: 旧JSON或未知源payload不能伪造StaticUv0图片/node",
        ));
    }
    if bytes.len() < HEADER {
        return Err(fail("不支持的version/截断头"));
    }
    let version = u16::from_le_bytes(bytes[8..10].try_into().expect("头已检查"));
    if !matches!(version, 2..=13) {
        return Err(fail("不支持的version/截断头"));
    }
    let json_len = u64::from_le_bytes(bytes[10..18].try_into().expect("头已检查"));
    let payload_len = u64::from_le_bytes(bytes[18..26].try_into().expect("头已检查"));
    let total = checked_add(HEADER as u64, checked_add(json_len, payload_len)?)?;
    if total != bytes.len() as u64
        || total > limits.max_output_bytes
        || json_len > limits.max_json_bytes
        || checked_add(total, payload_len)? > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    if Sha256::digest(&bytes[HEADER..]).as_slice() != &bytes[26..58] {
        return Err(fail("metadata/payload摘要不符"));
    }
    let json_end = HEADER
        .checked_add(usize::try_from(json_len).map_err(source::io_error)?)
        .ok_or_else(source::budget_error)?;
    // 先在有界JSON Value上验证顶级计数，再创建typed目录；不是先任意Vec再限额。
    let value: serde_json::Value =
        serde_json::from_slice(&bytes[HEADER..json_end]).map_err(source::io_error)?;
    let mut records = 0u64;
    for key in ["meshes", "materials", "images"] {
        records = checked_add(
            records,
            value[key]
                .as_array()
                .ok_or_else(|| fail("目录类型无效"))?
                .len() as u64,
        )?;
    }
    if records > limits.max_records.into() {
        return Err(source::budget_error());
    }
    let bounds_records = metadata::validate(&value, version, limits)?;
    // 72B source metric仍与wire+typed bank联合；在typed目录副本之前先准入。
    let metric_bytes = value["meshes"]
        .as_array()
        .expect("计数已检查")
        .iter()
        .filter(|m| m.get("volume_transform").is_some())
        .count() as u64
        * 72;
    if checked_add(checked_add(total, payload_len)?, metric_bytes)? > limits.max_working_bytes {
        return Err(source::budget_error());
    }
    if bounds_records > u64::from(limits.max_records)
        || checked_add(
            checked_add(total, payload_len)?,
            bounds_records * std::mem::size_of::<Option<ModelJointBounds>>() as u64,
        )? > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    let metadata: schema::Metadata = serde_json::from_value(value).map_err(source::io_error)?;
    if version < 13
        && metadata
            .materials
            .iter()
            .flat_map(|m| m.texture_references())
            .any(|r| {
                matches!(
                    r.recipe,
                    crate::TextureMipRecipe::Color {
                        alpha: crate::TextureAlphaFilter::MaskAreaProbability { .. }
                    }
                )
            })
    {
        return Err(fail("MASK面积概率用途需要模型v13，不能伪装为旧版本"));
    }
    if version < 12
        && metadata
            .materials
            .iter()
            .flat_map(|m| m.texture_references())
            .any(|r| material::is_coverage(r.recipe))
    {
        return Err(fail("MASK覆盖用途需要模型v12，不能伪装为旧版本"));
    }
    if version == 2
        && metadata
            .materials
            .iter()
            .flat_map(|material| material.texture_references())
            .any(|reference| !reference.sampler.is_default())
    {
        return Err(fail("自定义sampler需要模型v3，不能伪装为旧v2"));
    }
    if version < 4
        && (metadata.meshes.iter().any(|m| m.has_uv1)
            || metadata
                .materials
                .iter()
                .flat_map(|m| m.texture_references())
                .any(|r| !r.uv_transform.is_default()))
    {
        return Err(fail("UV1/坐标变换需要模型v4，不能伪装为旧版本"));
    }
    let data = &bytes[json_end..];
    let mut cursor = 0u64;
    let mut morph_headers = 0u64;
    for mesh in &metadata.meshes {
        let geometry_stride = if mesh.has_uv1 { 56 } else { 48 };
        let stride = geometry_stride + if mesh.skin_binding.is_some() { 48 } else { 0 };
        let expected = u64::from(mesh.vertices)
            .checked_mul(stride)
            .and_then(|n| n.checked_add(u64::from(mesh.indices) * 4))
            .ok_or_else(source::budget_error)?;
        if mesh.vertices == 0
            || mesh.indices == 0
            || !mesh.indices.is_multiple_of(3)
            || mesh.bank.bytes != expected
        {
            return Err(fail("几何bank类型/长度不符"));
        }
        mesh.tangent_diagnostics.validate(mesh.indices as usize)?;
        contiguous(data, mesh.bank, &mut cursor)?;
        let raw = bytes_slice(data, mesh.bank)?;
        let vertices_bytes = mesh.vertices as usize * stride as usize;
        for index in 0..mesh.vertices as usize {
            let start = index * stride as usize;
            for word in raw[start..start + geometry_stride as usize]
                .as_chunks::<4>()
                .0
            {
                if !f32::from_bits(u32::from_le_bytes(*word)).is_finite() {
                    return Err(fail("几何bank包含非有限floatbits"));
                }
            }
        }
        for word in raw[vertices_bytes..].as_chunks::<4>().0 {
            if u32::from_le_bytes(*word) >= mesh.vertices {
                return Err(fail("几何bank索引越界"));
            }
        }
        if let Some(span) = mesh.morph_targets {
            contiguous(data, span, &mut cursor)?;
            morph_headers = checked_add(morph_headers, morph::bank(mesh, data, limits)?)?;
        }
    }
    // 所有差值借用计划均在大型decode之前；连续性与几何银行同一游标。
    let bounds_bytes = metadata
        .meshes
        .iter()
        .filter_map(|m| m.skin_binding.as_ref())
        .try_fold(0u64, |n, s| {
            checked_add(
                n,
                (s.joint_bounds.len() as u64)
                    .checked_mul(std::mem::size_of::<Option<ModelJointBounds>>() as u64)
                    .ok_or_else(source::budget_error)?,
            )
        })?;
    let mut dynamic_limits = limits;
    dynamic_limits.max_records = limits
        .max_records
        .checked_sub(u32::try_from(records).map_err(source::io_error)?)
        .ok_or_else(source::budget_error)?;
    dynamic_limits.max_working_bytes = limits
        .max_working_bytes
        .checked_sub(checked_add(
            checked_add(total, payload_len)?,
            checked_add(
                checked_add(metric_bytes, morph_headers)?,
                bounds_bytes
                    .checked_mul(2)
                    .ok_or_else(source::budget_error)?,
            )?,
        )?)
        .ok_or_else(source::budget_error)?;
    let dynamic = metadata
        .dynamic_scene
        .map(|span| {
            contiguous(data, span, &mut cursor)?;
            dynamic::wire::plan(bytes_slice(data, span)?, dynamic_limits)
        })
        .transpose()?;
    if version < 11
        && dynamic
            .as_ref()
            .is_some_and(|d| dynamic::wire::has_morph(&d.scene))
    {
        return Err(fail("morph默认/曲线需要Model11，不能降成旧Model9"));
    }
    let dynamic_working = dynamic.as_ref().map_or(0, |d| d.working);
    if checked_add(
        checked_add(total, payload_len)?,
        checked_add(morph_headers, checked_add(dynamic_working, bounds_bytes)?)?,
    )? > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    skin::preflight(&metadata, data, dynamic.as_ref())?;
    let mut largest_statistics_copy = 0;
    for image in &metadata.images {
        contiguous(data, image.bank, &mut cursor)?;
        let bank = bytes_slice(data, image.bank)?;
        largest_statistics_copy =
            largest_statistics_copy.max(image_banks::validate(version, bank)?);
    }
    if cursor != payload_len {
        return Err(fail("bank目录有空洞、重叠或尾部"));
    }
    preflight::check(&metadata, data, limits)?;
    image_banks::check_peak(
        total,
        payload_len,
        largest_statistics_copy,
        checked_add(
            metric_bytes,
            checked_add(morph_headers, checked_add(dynamic_working, bounds_bytes)?)?,
        )?,
        limits,
    )?;
    Ok(ModelReadPlan {
        metadata,
        data,
        dynamic,
    })
}
pub fn validate_encoded_model_payload(bytes: &[u8], limits: ModelImportLimits) -> XorResult<()> {
    plan(bytes, limits).map(|_| ())
}
fn contiguous(data: &[u8], span: schema::Span, cursor: &mut u64) -> XorResult<()> {
    if span.offset != *cursor {
        return Err(fail("bank非连续或重叠"));
    }
    bytes_slice(data, span)?;
    *cursor = checked_add(*cursor, span.bytes)?;
    Ok(())
}
