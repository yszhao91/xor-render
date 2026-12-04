//! 原布局和写出职责从source叶拆出；统计只调用资产唯一codec。
use super::*;
impl SourceBanks<'_> {
    pub fn layout(&self) -> Result<Vec<BlobRecord>, Error> {
        let mut records = super::super::super::io::vector(self.sources.len())?;
        let mut offset = 0u64;
        for source in &self.sources {
            let (kind, count) = match source {
                Source::TerrainControl(v) => (
                    BlobKind::TerrainControl,
                    usize::try_from(
                        xor_asset::encoded_terrain_control_payload_byte_len(
                            v,
                            super::super::control_budget::codec_limits(self.limits, 0),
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
                            super::super::terrain_budget::codec_limits(self.limits, 0),
                        )
                        .map_err(|e| Error::invalid("高度源", "", e))?,
                    )
                    .map_err(|_| Error::AllocationFailed)?,
                ),
                Source::Animation(v) => (
                    BlobKind::Animation,
                    usize::try_from(super::super::animation::encoded_len(v, self.limits)?)
                        .map_err(|_| Error::AllocationFailed)?,
                ),
                Source::Lightmap(v) => (
                    BlobKind::Lightmap,
                    usize::try_from(
                        xor_asset::encoded_lightmap_payload_byte_len(
                            v.payload(),
                            super::super::lightmap_budget::codec_limits(self.limits, 0),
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
                            super::super::environment_budget::codec_limits(self.limits),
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
            let length = count as u64 * kind.wire_stride(); // collect已checked并限额。
            records.push(BlobRecord {
                kind,
                count: count as u64,
                offset,
                length,
                hash: [0; 32],
                maximum_index: None,
                environment_content: None,
            });
            offset += length;
        }
        Ok(records)
    }
    pub fn payload(
        &self,
        limits: Limits,
        records: &mut [BlobRecord],
        stats: &Stats,
        metadata_capacity: u64,
    ) -> Result<Vec<u8>, Error> {
        let has_controls = self
            .sources
            .iter()
            .any(|s| matches!(s, Source::TerrainControl(_)));
        let has_lightmaps = self
            .sources
            .iter()
            .any(|s| matches!(s, Source::Lightmap(_)));
        let has_heightfields = self
            .sources
            .iter()
            .any(|s| matches!(s, Source::Heightfield(_)));
        let gi_retained = if has_lightmaps {
            self.lightmap_encode_sources_bytes(stats)?
                .checked_add(stats.payload_bytes)
                .and_then(|n| n.checked_add(metadata_capacity))
                .ok_or_else(|| Error::invalid("光照图", "", "联合容量溢出"))?
        } else {
            0
        };
        let retained_for = |source: &crate::production::RenderLightmapAsset| {
            gi_retained
                .checked_sub(
                    source
                        .payload()
                        .logical_source_bytes()
                        .map_err(|e| Error::invalid("光照图", source.key(), e))?,
                )
                .ok_or_else(|| Error::invalid("光照图", source.key(), "联合来源容量失配"))
        };
        // 所有新GI临时wire的峰值先拒绝，再预留整个包；默认旧路径不改。
        if has_lightmaps {
            for value in &self.sources {
                if let Source::Lightmap(source) = value {
                    xor_asset::encoded_lightmap_payload_byte_len(
                        source.payload(),
                        super::super::lightmap_budget::codec_limits(limits, retained_for(source)?),
                    )
                    .map_err(|e| Error::invalid("光照图", source.key(), e))?;
                }
            }
        }
        // 高度源也预付整个实际writer，不能在临时wire存活时隐式倍增旧Vec。
        self.preflight_heightfields(limits, stats, metadata_capacity, stats.payload_bytes)?;
        self.preflight_controls(limits, stats, metadata_capacity, stats.payload_bytes)?;
        let mut writer = if has_lightmaps || has_heightfields || has_controls {
            Writer::with_capacity(limits.max_payload_bytes, stats.payload_bytes)?
        } else {
            Writer::new(limits.max_payload_bytes)
        };
        self.preflight_heightfields(limits, stats, metadata_capacity, writer.capacity() as u64)?;
        self.preflight_controls(limits, stats, metadata_capacity, writer.capacity() as u64)?;
        for source in &self.sources {
            match source {
                Source::TerrainControl(source) => {
                    let codec = super::super::control_budget::encoding_limits(
                        limits,
                        stats,
                        metadata_capacity,
                        source.logical_bytes(),
                        writer.capacity() as u64,
                    )?;
                    writer.bytes(
                        &xor_asset::encode_terrain_control_payload(source, codec)
                            .map_err(|e| Error::invalid("控制源", "", e))?,
                    )?;
                }
                Source::Heightfield(source) => {
                    let codec_limits = super::heightfield_encoding::codec_limits(
                        limits,
                        stats,
                        metadata_capacity,
                        source.logical_bytes(),
                        writer.capacity() as u64,
                    )?;
                    writer.bytes(
                        &xor_asset::encode_heightfield_payload(source, codec_limits)
                            .map_err(|e| Error::invalid("高度源", "", e))?,
                    )?;
                }
                Source::Animation(source) => {
                    super::super::animation::write(&mut writer, source, limits)?
                }
                Source::Lightmap(source) => {
                    writer.bytes(
                        &xor_asset::encode_lightmap_payload(
                            source.payload(),
                            super::super::lightmap_budget::codec_limits(
                                limits,
                                retained_for(source)?,
                            ),
                        )
                        .map_err(|e| Error::invalid("光照图", source.key(), e))?,
                    )?;
                }
                Source::Vertex(vertices) => {
                    for v in vertices.iter() {
                        for f in v
                            .position
                            .iter()
                            .chain(&v.normal)
                            .chain(&v.uv)
                            .chain(&v.tangent)
                        {
                            writer.f32(*f)?;
                        }
                    }
                }
                Source::Index(indices) => {
                    for i in indices.iter() {
                        writer.u32(*i)?;
                    }
                }
                Source::Uv1(uv) => {
                    for row in uv.iter() {
                        for value in row {
                            writer.f32(*value)?;
                        }
                    }
                }
                Source::Environment(source) => {
                    writer.bytes(
                        &xor_asset::encode_environment_payload(
                            source.payload(),
                            super::super::environment_budget::codec_limits(limits),
                        )
                        .map_err(|e| Error::invalid("环境", source.key(), e))?,
                    )?;
                }
                Source::NormalMoments(chain) => {
                    writer.bytes(
                        &chain
                            .encode()
                            .map_err(|e| Error::invalid("法线矩", "", e))?,
                    )?;
                }
                Source::Bytes(bytes) => {
                    writer.bytes(bytes)?;
                }
            }
        }
        let payload = writer.finish();
        for record in records {
            record.hash = Sha256::digest(record.slice(&payload)?).into();
        }
        Ok(payload)
    }
}
