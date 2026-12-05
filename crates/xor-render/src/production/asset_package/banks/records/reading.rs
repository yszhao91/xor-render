//! 原bank读取纯迁移；控制源独立kind10，只在V31准入。
use super::*;
/// 在任何typed Arc创建前闭合布局、摘要和标量有限性；不信任wire struct布局。
pub(in crate::production::asset_package) fn read_records(
    reader: &mut Reader<'_>,
    count: u32,
    payload: &[u8],
    stats: &mut Stats,
) -> Result<Vec<BlobRecord>, Error> {
    let n = reader.check_count(count, 57)?;
    let mut result = vector(n)?;
    let mut boundary = 0u64;
    for id in 0..count {
        let kind = match reader.u8()? {
            1 => BlobKind::Vertex,
            2 => BlobKind::Index,
            3 => BlobKind::Bytes,
            4 => BlobKind::Uv1,
            5 => BlobKind::NormalMoments,
            6 => BlobKind::Environment,
            7 => BlobKind::Animation,
            8 => BlobKind::Lightmap,
            9 => BlobKind::Heightfield,
            10 => BlobKind::TerrainControl,
            _ => return Err(Error::invalid("bank", "", "未知类型")),
        };
        let elements = reader.u64()?;
        let offset = reader.u64()?;
        let length = reader.u64()?;
        let hash = reader.take(32)?.try_into().unwrap();
        if offset != boundary || elements.checked_mul(kind.wire_stride()) != Some(length) {
            return Err(Error::invalid("bank", "", "重叠、空洞或类型长度不匹配"));
        }
        boundary = boundary
            .checked_add(length)
            .ok_or_else(|| Error::invalid("bank", "", "偏移溢出"))?;
        limit("payload字节", boundary, reader.limits.max_payload_bytes)?;
        usize::try_from(elements).map_err(|_| Error::AllocationFailed)?;
        let mut record = BlobRecord {
            kind,
            count: elements,
            offset,
            length,
            hash,
            maximum_index: None,
            environment_content: None,
        };
        let data = record.slice(payload)?;
        if <[u8; 32]>::from(Sha256::digest(data)) != hash {
            return Err(Error::IntegrityMismatch { record: Some(id) });
        }
        let bytes = if kind == BlobKind::TerrainControl {
            xor_asset::probe_terrain_control_payload(
                data,
                super::super::control_budget::codec_limits(reader.limits, 0),
            )
            .map_err(|e| Error::invalid("控制源", "", e))?
            .rgba
            .len() as u64
        } else if kind == BlobKind::Heightfield {
            xor_asset::probe_heightfield_payload(
                data,
                super::super::terrain_budget::codec_limits(reader.limits, 0),
            )
            .map_err(|e| Error::invalid("高度源", "", e))?
            .decoded_bytes()
        } else if kind == BlobKind::Lightmap {
            let probe = xor_asset::probe_lightmap_payload(
                data,
                super::super::lightmap_budget::codec_limits(reader.limits, 0),
            )
            .map_err(|e| Error::invalid("光照图", "", e))?;
            reader.account_string_bytes(probe.manifest().hdr_path.len())?;
            for receiver in &probe.manifest().receivers {
                reader.account_string_bytes(receiver.object_id.len())?;
            }
            for text in probe.metadata().exposure_encoded() {
                reader.account_string_bytes(text.len())?;
            }
            super::super::lightmap_budget::decoded_bytes(&probe)?
        } else if kind == BlobKind::Animation {
            let plan = super::super::animation::AnimationPlan::new(data, reader.limits)?;

            let mut failure = None;
            plan.source.visit_clip_names(|text| {
                if failure.is_none() {
                    failure = reader.account_string_bytes(text.len()).err();
                }
            });
            if let Some(error) = failure {
                return Err(error);
            }
            plan.decoded_bytes
        } else if kind == BlobKind::NormalMoments {
            xor_asset::NormalMomentChain::inspect_encoded(data)
                .map_err(|e| Error::invalid("法线矩", "", e))?
        } else if kind == BlobKind::Environment {
            let probe = xor_asset::probe_environment_payload(
                data,
                super::super::environment_budget::codec_limits(reader.limits),
            )
            .map_err(|e| Error::invalid("环境", "", e))?;
            for text in probe.metadata().exposure_encoded() {
                reader.account_string_bytes(text.len())?;
            }
            record.environment_content = Some(super::super::environment_budget::content_id(&probe));
            super::super::environment_budget::decoded_bytes(&probe)?
        } else {
            elements
                .checked_mul(kind.decoded_stride())
                .ok_or_else(|| Error::invalid("bank", "", "解码字节溢出"))?
        };
        add(
            "解码独占载荷字节",
            &mut stats.decoded_unique_payload_bytes,
            bytes,
            reader.limits.max_decoded_payload_bytes,
        )?;
        match kind {
            BlobKind::Vertex | BlobKind::Uv1 => {
                if data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|b| !f32::from_bits(u32::from_le_bytes(*b)).is_finite())
                {
                    return Err(Error::invalid("顶点", "", "非有限数值"));
                }
                if kind == BlobKind::Vertex {
                    stats.vertex_bank_count += 1;
                }
            }
            BlobKind::Index => {
                record.maximum_index = data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .max();
                stats.index_bank_count += 1;
            }
            BlobKind::Environment => {
                stats.byte_bank_count += 1;
                stats.environment_bank_count += 1;
            }
            BlobKind::Lightmap => {
                stats.byte_bank_count += 1;
                stats.lightmap_bank_count += 1;
            }
            BlobKind::Heightfield => {
                stats.byte_bank_count += 1;
                stats.heightfield_bank_count += 1;
            }
            BlobKind::TerrainControl => {
                stats.byte_bank_count += 1;
                stats.terrain_control_bank_count += 1;
            }
            BlobKind::Animation => stats.animation_bank_count += 1,
            BlobKind::Bytes | BlobKind::NormalMoments => stats.byte_bank_count += 1,
        }
        result.push(record);
    }
    if boundary != payload.len() as u64 {
        return Err(Error::invalid("payload", "", "未引用尾部字节"));
    }
    stats.payload_bytes = boundary;
    Ok(result)
}
