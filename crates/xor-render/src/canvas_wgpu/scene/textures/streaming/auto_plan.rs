//! Auto只发布真正完成的同源候选；尚在排队的作者来源不伪造采样尾。
use super::super::{
    cache::{TextureAction, TextureUpdatePlan},
    TextureCache, TextureDeviceProfile, TexturePolicies,
};
use super::*;
use crate::canvas_wgpu::{resource_budget::ResourceBudget, CanvasRenderError};
use crate::production::RenderAssetSnapshot;
use std::collections::HashSet;

pub(in crate::canvas_wgpu::scene::textures) fn plan(
    cache: Option<&TextureCache>,
    assets: &RenderAssetSnapshot,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    budget: &ResourceBudget,
    policies: TexturePolicies,
    mode: super::super::TexturePlanMode,
) -> Result<TextureUpdatePlan, CanvasRenderError> {
    let sources = directory::build(
        assets,
        cache.map(|c| &c.streaming.sources),
        profile,
        max_chunk,
        policies,
    )?;
    let mut directory = Vec::new();
    let mut decisions = Vec::new();
    let mut scales = super::super::metadata::directory(sources.len())?;
    let mut provenances = HashMap::new();
    let mut actions = Vec::new();
    let mut live = HashSet::new();
    let mut promoted = HashSet::new();
    let mut physical = HashSet::new();
    let mut physical_owners = HashMap::new();
    let mut count = 4u32;
    let mut levels = 4u32;
    for (key, source) in &sources {
        // 配方资格来自同次完整作者验证；fallback阶段并不宣称已经驻留该作者Texture。
        if let Some(p) = source.asset.mip_provenance {
            provenances.insert(key.clone(), p);
        }
        let ready = cache
            .and_then(|c| c.streaming.candidates.get(key))
            .filter(|c| Arc::ptr_eq(&c.owner.source, source) && c.ready());
        // 同key新来源尚未完成时保旧实际Texture/尾/配对元数据。
        // 取消恢复只能信任已完成Auto版本，不能信任旧legacy编码时目录。
        let active = cache
            .filter(|c| {
                mode == super::super::TexturePlanMode::Normal
                    || c.streaming.active_sources.contains_key(key)
            })
            .and_then(|c| c.textures.get(key));
        let texture = if let Some(candidate) = ready {
            promoted.insert(key.clone());
            actions.push(TextureAction::Promote {
                key: key.clone(),
                owner: candidate.owner.clone(),
            });
            Some(&candidate.owner.texture)
        } else {
            active
        };
        if let Some(texture) = texture {
            physical_owners.insert(
                key.clone(),
                (
                    texture.lease.allocation_identity(),
                    false,
                    Some(texture.lease.id()),
                ),
            );
            live.insert(key.clone());
            let r = texture.revision;
            directory.push(super::super::directory::descriptor(key, r));
            let decision = ready
                .map(|c| {
                    c.owner
                        .source
                        .tails
                        .iter()
                        .find(|t| t.revision == r)
                        .expect("已完成候选合法尾")
                        .decision
                        .clone()
                })
                .or_else(|| {
                    cache.and_then(|c| c.encoding_decisions.iter().find(|d| d.key == *key).cloned())
                })
                .expect("当前真实owner与编码决定一起发布");
            decisions.push(decision);
            scales.insert(key.clone(), r.sampling_metadata());
            if let Some(p) = r.mip_provenance {
                provenances.insert(key.clone(), p);
            } else {
                provenances.remove(key);
            }
            if physical.insert(texture.lease.allocation_identity()) {
                count = count
                    .checked_add(1)
                    .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
                levels = levels
                    .checked_add(r.mip_count as u32)
                    .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            }
        }
    }
    directory.sort_unstable_by(|a, b| a.key.cmp(&b.key));
    decisions.sort_unstable_by(|a, b| a.key.cmp(&b.key));
    let physical_graph = super::super::cache::graph::from_owners(&directory, &physical_owners)?;
    let mut moments = super::super::normal_moments::MomentPlan::new(
        cache.map(|c| &c.normal_moments),
        &RenderAssetSnapshot::default(),
        &[],
        profile,
        max_chunk,
        mode,
        policies.normal_statistics,
    )?;
    let mut moment_directory = Vec::new();
    if policies.normal_statistics {
        for author in &directory {
            let ready = cache
                .and_then(|c| c.streaming.candidates.get(&author.key))
                .filter(|_| promoted.contains(&author.key));
            let pair = ready
                .and_then(|c| c.owner.moments.as_ref())
                .or_else(|| cache.and_then(|c| c.normal_moments.pairs.get(&author.key)));
            let Some(revision) = pair.and_then(|p| p.revision.as_ref()) else {
                continue;
            };
            if revision.descriptor.texture_revision != author.source_revision
                || revision.descriptor.first_source_mip != author.first_source_mip
                || revision.descriptor.extent != author.extent
                || revision.descriptor.mip_count != author.mip_count
            {
                continue;
            }
            moments.live.insert(author.key.clone());
            moments.flags.insert(author.key.clone(), revision.flags);
            moments.resources += 2;
            moments.mip_levels += author.mip_count * 2;
            moment_directory.push(revision.descriptor.clone());
        }
    }
    moment_directory.sort_unstable_by(|a, b| a.texture_key.cmp(&b.texture_key));
    moments.directory = moment_directory.into();
    if let Some(current) = cache.filter(|c| c.normal_moments.directory == moments.directory) {
        moments.directory = current.normal_moments.directory.clone();
    }
    count = count
        .checked_add(moments.resources)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    levels = levels
        .checked_add(moments.mip_levels)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let fallback = cache.is_none();
    let bytes = moments
        .new_bytes
        .checked_add(if fallback {
            super::super::resident::FALLBACK_CAPACITY_BYTES
        } else {
            0
        })
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let staging_bytes = moments.staging_bytes;
    let directory: Arc<[_]> = directory.into();
    let decisions: Arc<[_]> = decisions.into();
    let directory = cache
        .filter(|c| c.residency_directory == directory)
        .map_or(directory.clone(), |c| c.residency_directory.clone());
    let decisions = cache
        .filter(|c| c.encoding_decisions == decisions)
        .map_or(decisions.clone(), |c| c.encoding_decisions.clone());
    Ok(TextureUpdatePlan {
        actions,
        streaming_sources: Some(sources),
        normal_moments: moments,
        live,
        rejected: 0,
        fallback_needed: fallback,
        reservation: super::super::resident::reserve(budget, bytes)?,
        expected_resource_count: count,
        expected_mip_levels: levels,
        sampling_metadata: scales,
        mip_provenances: provenances,
        residency_directory: directory,
        encoding_decisions: decisions,
        staging_bytes,
        physical_graph,
    })
}
