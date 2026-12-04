//! 原同源图codec和48字节行；不依赖Rust布局或另一套Serde。
use super::super::super::io::Writer;
use super::*;
use crate::production::{RenderMeshAnimation, RenderPrimitiveAnimation};

pub(in crate::production::asset_package) fn encoded_len(
    value: &RenderMeshAnimation,
    limits: Limits,
) -> Result<u64, Error> {
    let mut count = 20u64
        .checked_add(
            xor_asset::encoded_model_dynamic_scene_byte_len(&value.source, codec_limits(limits))
                .map_err(invalid)?,
        )
        .ok_or_else(overflow)?;
    if value.primitives.len() > limits.max_submesh_records as usize {
        return Err(invalid("动态基元数超过原子网格额度"));
    }
    let morph = has_morph(value);
    for p in &value.primitives {
        count = count.checked_add(13).ok_or_else(overflow)?;
        if let Some(s) = &p.skin {
            let rows = u64::try_from(s.vertices.len()).map_err(|_| overflow())?;
            let bounds = u64::try_from(s.joint_bounds.len()).map_err(|_| overflow())?;
            if rows != u64::from(p.vertex_count) || bounds > 65536 {
                return Err(invalid("skin行或joint支持目录未配对"));
            }
            count = count
                .checked_add(12)
                .and_then(|n| rows.checked_mul(48).and_then(|r| n.checked_add(r)))
                .and_then(|n| n.checked_add(bounds))
                .ok_or_else(overflow)?;
            for b in s.joint_bounds.iter().flatten() {
                if b.min.iter().chain(&b.max).any(|v| !v.is_finite())
                    || (0..3).any(|i| b.min[i] > b.max[i])
                {
                    return Err(invalid("joint支持盒非法"));
                }
                count = count.checked_add(24).ok_or_else(overflow)?;
            }
        }
        let bytes = morph_length(value, p, limits)?;
        if morph {
            count = count
                .checked_add(8)
                .and_then(|n| n.checked_add(bytes))
                .ok_or_else(overflow)?;
        }
    }
    if count > limits.max_payload_bytes {
        return Err(invalid("动态wire超过原payload额度"));
    }
    Ok(count)
}

pub(in crate::production::asset_package) fn write(
    writer: &mut Writer,
    value: &RenderMeshAnimation,
    limits: Limits,
) -> Result<(), Error> {
    let expected = encoded_len(value, limits)?;
    let start = writer.len();
    let morph = has_morph(value);
    writer.bytes(if morph { MORPH_MAGIC } else { MAGIC })?;
    let graph = xor_asset::encode_model_dynamic_scene(&value.source, codec_limits(limits))
        .map_err(invalid)?;
    writer.u64(graph.len() as u64)?;
    writer.bytes(&graph)?;
    writer.u32(u32::try_from(value.primitives.len()).map_err(|_| overflow())?)?;
    for p in &value.primitives {
        writer.u32(p.vertex_start)?;
        writer.u32(p.vertex_count)?;
        writer.u32(p.node)?;
        writer.boolean(p.skin.is_some())?;
        if let Some(s) = &p.skin {
            writer.u32(s.skin)?;
            writer.u32(u32::try_from(s.vertices.len()).map_err(|_| overflow())?)?;
            for row in &s.vertices {
                for &j in &row.joints {
                    writer.bytes(&j.to_le_bytes())?;
                }
                for &w in &row.weights {
                    writer.f32(w)?;
                }
            }
            writer.u32(u32::try_from(s.joint_bounds.len()).map_err(|_| overflow())?)?;
            for bound in &s.joint_bounds {
                writer.boolean(bound.is_some())?;
                if let Some(b) = bound {
                    for &v in b.min.iter().chain(&b.max) {
                        writer.f32(v)?;
                    }
                }
            }
        }
        if morph {
            let bytes = morph_length(value, p, limits)?;
            writer.u64(bytes)?;
            if bytes != 0 {
                let bank = xor_asset::encode_model_morph_targets(
                    &p.morph_targets,
                    p.vertex_count as usize,
                    codec_limits(limits),
                )
                .map_err(invalid)?;
                writer.bytes(&bank)?;
            }
        }
    }
    if (writer.len() - start) as u64 != expected {
        return Err(invalid("动态wire计费与写出不一致"));
    }
    Ok(())
}

fn has_morph(value: &RenderMeshAnimation) -> bool {
    value.primitives.iter().any(|p| !p.morph_targets.is_empty())
        || value
            .source
            .nodes
            .iter()
            .any(|n| !n.morph_weights.is_empty())
}

/// 同源node权重与每个基元target数量配对；绝不截断或归一化作者值。
fn morph_length(
    value: &RenderMeshAnimation,
    p: &RenderPrimitiveAnimation,
    limits: Limits,
) -> Result<u64, Error> {
    let node = value
        .source
        .nodes
        .get(p.node as usize)
        .ok_or_else(|| invalid("morph node不存在"))?;
    if node.morph_weights.len() != p.morph_targets.len() {
        return Err(invalid("同源node权重与基元target数量不一致"));
    }
    if p.morph_targets.is_empty() {
        return Ok(0);
    }
    xor_asset::encoded_model_morph_targets_byte_len(
        &p.morph_targets,
        p.vertex_count as usize,
        codec_limits(limits),
    )
    .map_err(invalid)
}
