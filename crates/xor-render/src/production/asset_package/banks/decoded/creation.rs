//! 银行创建沿原完整sourceproof/联合预算，父叶只保类型和有界访问。
use super::*;
impl DecodedBanks {
    /// 所有descriptor和引用先验证后才消费；每个目录ID只创建一个Arc。
    pub fn new(
        records: &[BlobRecord],
        payload: &[u8],
        limits: super::super::super::RenderAssetPackageLimits,
        decoded_total: u64,
    ) -> Result<Self, Error> {
        let mut banks = vector(records.len())?;
        for r in records {
            let data = r.slice(payload)?;
            let bank = match r.kind {
                BlobKind::TerrainControl => {
                    let source_bytes = xor_asset::probe_terrain_control_payload(
                        data,
                        super::super::control_budget::codec_limits(limits, 0),
                    )
                    .map_err(|e| Error::invalid("控制源", "", e))?
                    .rgba
                    .len() as u64;
                    let retained = decoded_total
                        .checked_sub(source_bytes)
                        .and_then(|n| n.checked_add((payload.len() - data.len()) as u64))
                        .ok_or_else(|| Error::invalid("控制源", "", "联合来源容量溢出"))?;
                    Bank::TerrainControl(Arc::new(
                        xor_asset::decode_terrain_control_payload(
                            data,
                            super::super::control_budget::codec_limits(limits, retained),
                        )
                        .map_err(|e| Error::invalid("控制源", "", e))?,
                    ))
                }
                BlobKind::Heightfield => {
                    let source_bytes = xor_asset::probe_heightfield_payload(
                        data,
                        super::super::terrain_budget::codec_limits(limits, 0),
                    )
                    .map_err(|e| Error::invalid("高度源", "", e))?
                    .decoded_bytes();
                    let retained = decoded_total
                        .checked_sub(source_bytes)
                        .and_then(|n| n.checked_add((payload.len() - data.len()) as u64))
                        .ok_or_else(|| Error::invalid("高度源", "", "联合来源容量溢出"))?;
                    Bank::Heightfield(Arc::new(
                        xor_asset::decode_heightfield_payload(
                            data,
                            super::super::terrain_budget::codec_limits(limits, retained),
                        )
                        .map_err(|e| Error::invalid("高度源", "", e))?,
                    ))
                }
                BlobKind::Lightmap => {
                    let probe = xor_asset::probe_lightmap_payload(
                        data,
                        super::super::lightmap_budget::codec_limits(limits, 0),
                    )
                    .map_err(|e| Error::invalid("光照图", "", e))?;
                    let retained = decoded_total
                        .checked_sub(super::super::lightmap_budget::decoded_bytes(&probe)?)
                        .and_then(|n| n.checked_add((payload.len() - data.len()) as u64))
                        .ok_or_else(|| Error::invalid("光照图", "", "联合费用失配"))?;
                    Bank::Lightmap(Some(
                        probe
                            .into_payload(super::super::lightmap_budget::codec_limits(
                                limits, retained,
                            ))
                            .map_err(|e| Error::invalid("光照图", "", e))?,
                    ))
                }
                BlobKind::Animation => Bank::Animation(
                    super::super::animation::AnimationPlan::new(data, limits)?.into_asset()?,
                ),
                BlobKind::Vertex => {
                    let mut vertices =
                        vector(usize::try_from(r.count).map_err(|_| Error::AllocationFailed)?)?;
                    for b in data.as_chunks::<48>().0 {
                        let mut f = [0f32; 12];
                        for (v, bytes) in f.iter_mut().zip(b.as_chunks::<4>().0) {
                            *v = f32::from_bits(u32::from_le_bytes(*bytes));
                        }
                        vertices.push(RenderMeshVertex {
                            position: f[0..3].try_into().unwrap(),
                            normal: f[3..6].try_into().unwrap(),
                            uv: f[6..8].try_into().unwrap(),
                            tangent: f[8..12].try_into().unwrap(),
                        });
                    }
                    Bank::Vertex(vertices.into())
                }
                BlobKind::Index => {
                    let mut indices =
                        vector(usize::try_from(r.count).map_err(|_| Error::AllocationFailed)?)?;
                    indices.extend(
                        data.as_chunks::<4>()
                            .0
                            .iter()
                            .map(|b| u32::from_le_bytes(*b)),
                    );
                    Bank::Index(indices.into())
                }
                BlobKind::Uv1 => {
                    let mut uv =
                        vector(usize::try_from(r.count).map_err(|_| Error::AllocationFailed)?)?;
                    uv.extend(data.as_chunks::<8>().0.iter().map(|row| {
                        [
                            f32::from_bits(u32::from_le_bytes(row[..4].try_into().unwrap())),
                            f32::from_bits(u32::from_le_bytes(row[4..].try_into().unwrap())),
                        ]
                    }));
                    Bank::Uv1(uv.into())
                }
                BlobKind::Environment => Bank::Environment(Some(
                    xor_asset::decode_environment_payload(
                        data,
                        super::super::environment_budget::codec_limits(limits),
                    )
                    .map_err(|e| Error::invalid("环境", "", e))?,
                )),
                BlobKind::NormalMoments => Bank::NormalMoments(Arc::new(
                    xor_asset::NormalMomentChain::decode(data)
                        .map_err(|e| Error::invalid("法线矩", "", e))?,
                )),
                BlobKind::Bytes => {
                    let mut bytes = vector(data.len())?;
                    bytes.extend_from_slice(data);
                    Bank::Bytes(bytes.into())
                }
            };
            banks.push(bank);
        }
        Ok(Self { banks })
    }
}
