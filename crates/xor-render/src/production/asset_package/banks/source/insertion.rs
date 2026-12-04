//! 唯一共享银行准入/联合费用职责，从冷收集叶拆出。
use super::*;
impl<'a> SourceBanks<'a> {
    pub(super) fn insert(
        &mut self,
        key: (u8, usize, usize),
        value: Source<'a>,
        limits: Limits,
        stats: &mut Stats,
    ) -> Result<(), Error> {
        if self.ids.contains_key(&key) {
            return Ok(());
        }
        let count = self.sources.len() as u64 + 1;
        limit("bank数", count, limits.max_blob_records.into())?;
        let (kind, elements) = match &value {
            Source::TerrainControl(v) => (
                BlobKind::TerrainControl,
                usize::try_from(
                    xor_asset::encoded_terrain_control_payload_byte_len(
                        v,
                        super::super::control_budget::codec_limits(limits, 0),
                    )
                    .map_err(|e| Error::invalid("控制源", "", e))?,
                )
                .map_err(|_| Error::AllocationFailed)?,
            ),
            Source::Heightfield(v) => (
                BlobKind::Heightfield,
                usize::try_from(
                    xor_asset::encoded_heightfield_payload_byte_len(
                        v,
                        super::super::terrain_budget::codec_limits(limits, 0),
                    )
                    .map_err(|e| Error::invalid("高度源", "", e))?,
                )
                .map_err(|_| Error::AllocationFailed)?,
            ),
            Source::Animation(v) => (
                BlobKind::Animation,
                usize::try_from(super::super::animation::encoded_len(v, limits)?)
                    .map_err(|_| Error::AllocationFailed)?,
            ),
            Source::Lightmap(v) => (
                BlobKind::Lightmap,
                usize::try_from(
                    xor_asset::encoded_lightmap_payload_byte_len(
                        v.payload(),
                        super::super::lightmap_budget::codec_limits(limits, 0),
                    )
                    .map_err(|e| Error::invalid("光照图", v.key(), e))?,
                )
                .map_err(|_| Error::AllocationFailed)?,
            ),
            Source::Vertex(v) => (BlobKind::Vertex, v.len()),
            Source::Index(v) => (BlobKind::Index, v.len()),
            Source::Bytes(v) => (BlobKind::Bytes, v.len()),
            Source::Uv1(v) => (BlobKind::Uv1, v.len()),
            Source::Environment(v) => (
                BlobKind::Environment,
                usize::try_from(
                    xor_asset::encoded_environment_payload_byte_len(
                        v.payload(),
                        super::super::environment_budget::codec_limits(limits),
                    )
                    .map_err(|e| Error::invalid("环境", v.key(), e))?,
                )
                .map_err(|_| Error::AllocationFailed)?,
            ),
            Source::NormalMoments(v) => (
                BlobKind::NormalMoments,
                usize::try_from(
                    v.encoded_byte_len()
                        .map_err(|e| Error::invalid("法线矩", "", e))?,
                )
                .map_err(|_| Error::AllocationFailed)?,
            ),
        };
        let wire = (elements as u64)
            .checked_mul(kind.wire_stride())
            .ok_or_else(|| Error::invalid("bank", "", "字节溢出"))?;
        let decoded = if let Source::TerrainControl(v) = &value {
            v.logical_bytes()
        } else if let Source::Heightfield(v) = &value {
            v.logical_bytes()
        } else if let Source::Lightmap(v) = &value {
            super::super::lightmap_budget::source_bytes(v, limits)?
        } else if let Source::NormalMoments(v) = &value {
            v.logical_bytes()
                .map_err(|e| Error::invalid("法线矩", "", e))?
        } else if let Source::Environment(v) = &value {
            super::super::environment_budget::source_bytes(v, limits)?
        } else if let Source::Animation(v) = &value {
            v.working_bytes()
                .map_err(|e| Error::invalid("动画bank", "", e))?
        } else {
            (elements as u64)
                .checked_mul(kind.decoded_stride())
                .ok_or_else(|| Error::invalid("bank", "", "解码容量溢出"))?
        };
        add(
            "payload字节",
            &mut stats.payload_bytes,
            wire,
            limits.max_payload_bytes,
        )?;
        add(
            "解码独占载荷字节",
            &mut stats.decoded_unique_payload_bytes,
            decoded,
            limits.max_decoded_payload_bytes,
        )?;
        match kind {
            BlobKind::TerrainControl => {
                stats.byte_bank_count += 1;
                stats.terrain_control_bank_count += 1;
            }
            BlobKind::Lightmap => {
                stats.byte_bank_count += 1;
                stats.lightmap_bank_count += 1;
            }
            BlobKind::Heightfield => {
                stats.byte_bank_count += 1;
                stats.heightfield_bank_count += 1;
            }
            BlobKind::Animation => stats.animation_bank_count += 1,
            BlobKind::Vertex => stats.vertex_bank_count += 1,
            BlobKind::Index => stats.index_bank_count += 1,
            BlobKind::Environment => {
                stats.byte_bank_count += 1;
                stats.environment_bank_count += 1;
            }
            BlobKind::Bytes | BlobKind::NormalMoments => stats.byte_bank_count += 1,
            BlobKind::Uv1 => {}
        }
        self.ids
            .try_reserve(1)
            .map_err(|_| Error::AllocationFailed)?;
        self.sources
            .try_reserve(1)
            .map_err(|_| Error::AllocationFailed)?;
        self.ids.insert(key, self.sources.len() as u32);
        self.sources.push(value);
        Ok(())
    }
}
