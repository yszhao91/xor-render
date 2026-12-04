//! 冷源目录只克隆原Arc像素；真实BC/统计配对和合法尾在分配前完整验证。
use super::*;
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::textures::{TextureDeviceProfile, TexturePolicies, cache::source},
};
use crate::production::{MaterialTextureEncodingPolicy, RenderAssetSnapshot};
pub(in crate::canvas_wgpu::scene::textures) type SourceDirectory = HashMap<String, Arc<Source>>;

pub(super) fn build(
    assets: &RenderAssetSnapshot,
    current: Option<&SourceDirectory>,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    policies: TexturePolicies,
) -> Result<SourceDirectory, CanvasRenderError> {
    let moments = super::super::normal_moments::validate_sources(assets)?;
    let atlas_minimum = super::super::terrain_atlas::minimum_extents(assets);
    let mut result = SourceDirectory::new();
    result
        .try_reserve(assets.textures.len())
        .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
    for asset in &assets.textures {
        // 原入口保留非法旧None checker行为，坏Some则仍严格拒绝。
        if !source::validate_source(asset, profile, max_chunk, policies)? {
            result.remove(&asset.key);
            continue;
        }
        let moment = moments
            .get(asset.key.as_str())
            .filter(|_| policies.normal_statistics)
            .map(|s| s.chain.clone());
        if let Some(old) = current.and_then(|c| c.get(&asset.key)).filter(|old| {
            old.asset.as_ref() == asset
                && match (&old.moments, &moment) {
                    (None, None) => true,
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    _ => false,
                }
        }) {
            // format政策变化不能借旧合法尾；要求每个尾的决定与本次政策一致。
            let same_policy = old.tails.first().is_some_and(|t| match policies.encoding {
                MaterialTextureEncodingPolicy::Rgba8 => {
                    t.revision.derived_payload_digest.is_none() && t.decision.fallback.is_none()
                }
                _ => false,
            });
            let atlas_legal = atlas_minimum.get(&asset.key).is_none_or(|minimum| {
                old.tails.iter().all(|tail| {
                    super::super::terrain_atlas::valid_extent(tail.revision.extent, *minimum)
                })
            });
            if same_policy && atlas_legal {
                result.insert(asset.key.clone(), old.clone());
                continue;
            }
        }
        let mut tails = Vec::new();
        for first in 0..asset.mips.len() {
            let mip = &asset.mips[first];
            if atlas_minimum.get(&asset.key).is_some_and(|minimum| {
                !super::super::terrain_atlas::valid_extent([mip.width, mip.height], *minimum)
            }) {
                continue;
            }
            if mip.width.max(mip.height) > profile.limits().max_texture_dimension_2d {
                continue;
            }
            // 作者RGBA/BC可装一行不代表配对half可装；三owner必须都有合法分片。
            if moment.is_some() && (u64::from(mip.width) * 8).div_ceil(256) * 256 > max_chunk {
                continue;
            }
            // RequireBc7不偷偷切RGBA；非4整倍数base不是合法BC候选。
            if policies.encoding == MaterialTextureEncodingPolicy::RequireBc7
                && (!mip.width.is_multiple_of(4) || !mip.height.is_multiple_of(4))
            {
                continue;
            }
            let Some((revision, layout, decision)) =
                source::select_validated_at(asset, profile, max_chunk, policies, first)?
            else {
                continue;
            };
            let moments_bytes = if moment.is_some() {
                asset.mips[first..]
                    .iter()
                    .try_fold(0u64, |sum, m| {
                        sum.checked_add(
                            u64::from(m.width)
                                .checked_mul(u64::from(m.height))?
                                .checked_mul(16)?,
                        )
                    })
                    .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?
            } else {
                0
            };
            let total_bytes = layout
                .logical_bytes
                .checked_add(moments_bytes)
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            tails.push(Tail {
                revision,
                layout,
                decision,
                total_bytes,
            });
        }
        if tails.is_empty() {
            return Err(CanvasRenderError::InvalidTextureResidency {
                texture_key: asset.key.clone(),
                reason: "Auto没有实际Device/编码可接受的作者尾",
            });
        }
        let flags = moment
            .as_ref()
            .map_or(0, |m| super::super::normal_moments::gpu_flags(m));
        let next = Arc::new(Source {
            asset: Arc::new(asset.clone()),
            moments: moment,
            flags,
            tails,
        });
        let matched = current.and_then(|c| c.get(&asset.key)).filter(|old| {
            old.asset == next.asset
                && old.flags == next.flags
                && old.tails.len() == next.tails.len()
                && old
                    .tails
                    .iter()
                    .zip(&next.tails)
                    .all(|(a, b)| a.revision == b.revision && a.decision == b.decision)
                && match (&old.moments, &next.moments) {
                    (None, None) => true,
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    _ => false,
                }
        });
        result.insert(
            asset.key.clone(),
            matched.map_or(next.clone(), |old| old.clone()),
        );
    }
    // 软目标求解按实际所有来源求和；先拒绝算术溢出，热路径不靠panic兜底。
    result
        .values()
        .try_fold(0u64, |sum, source| {
            sum.checked_add(source.tails[0].total_bytes)
        })
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    Ok(result)
}
