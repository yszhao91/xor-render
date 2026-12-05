//! 最终来源的实际格式、块费用和整批预留；失败不修改cache也不提前抵扣旧owner。
use super::super::super::{
    directory,
    resident::{checked_capacity_sum, reserve, ResidentTextureLayout, FALLBACK_CAPACITY_BYTES},
};
use super::super::{source, TextureAction};
use super::*;

pub(super) fn plan(
    revisions: &HashMap<&str, Revision>,
    assets: &RenderAssetSnapshot,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    base: (
        TexturePlanBase,
        Option<&super::super::super::normal_moments::MomentCache>,
        Option<&HashMap<String, super::super::super::GpuTexture>>,
    ),
    budget: &ResourceBudget,
    policies: TexturePolicies,
) -> Result<TextureUpdatePlan, CanvasRenderError> {
    let (base, current_moments, current_textures) = base;
    let mut physical_plan = super::physical::PhysicalPlan::new(current_textures, base.mode);
    policies
        .residency
        .validate()
        .map_err(|reason| CanvasRenderError::InvalidTextureResidency {
            texture_key: String::new(),
            reason,
        })?;
    if base.fallback_needed {
        ResidentTextureLayout::new(
            profile.limits(),
            [8, 8],
            1,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        )?;
    }
    let last_indices = assets
        .textures
        .iter()
        .enumerate()
        .map(|(i, a)| (a.key.as_str(), i))
        .collect::<HashMap<_, _>>();
    let atlas_minimum = super::super::super::terrain_atlas::minimum_extents(assets);
    let mut actions = Vec::new();
    let mut sampling_metadata = super::super::super::metadata::directory(last_indices.len())?;
    let mut mip_provenances = HashMap::new();
    let mut residency_directory = Vec::with_capacity(last_indices.len());
    let mut encoding_decisions = Vec::with_capacity(last_indices.len());
    let mut rejected = 0;
    let mut staging_bytes = 0_u64;
    let mut new_capacity = if base.fallback_needed {
        FALLBACK_CAPACITY_BYTES
    } else {
        0
    };
    for (index, asset) in assets.textures.iter().enumerate() {
        let final_source = last_indices.get(asset.key.as_str()) == Some(&index);
        // 废弃来源仍严格核对Some，但不能让它的Require/设备/尾格式选择阻断最终合法来源。
        let selection_policies = if final_source {
            policies
        } else {
            TexturePolicies {
                encoding: crate::production::MaterialTextureEncodingPolicy::Rgba8,
                ..policies
            }
        };
        let selected = source::select_source(asset, profile, max_chunk, selection_policies);
        // 坏Some无论是否废弃/当前选择RGBA都必须拒绝；仅旧Device无效来源保留诊断行为。
        let selected = match selected {
            Err(error @ CanvasRenderError::InvalidTextureEncoding { .. }) => return Err(error),
            Err(error @ CanvasRenderError::InvalidTextureMipProvenance { .. }) => {
                return Err(error);
            }
            result if final_source => result?,
            result => result.unwrap_or(None),
        };
        let Some((revision, layout, decision)) = selected else {
            rejected += 1;
            if final_source {
                actions.push(TextureAction::Remove(asset.key.clone()));
            }
            continue;
        };
        if !final_source {
            continue;
        }
        if atlas_minimum.get(&asset.key).is_some_and(|minimum| {
            !super::super::super::terrain_atlas::valid_extent(revision.extent, *minimum)
        }) {
            return Err(CanvasRenderError::InvalidTextureResidency {
                texture_key: asset.key.clone(),
                reason: "三层地表atlas驻留必须保留至少2×2独立层尾及正方形二次幂页",
            });
        }
        let physical = super::super::physical::ColdPhysicalIdentity::capture(asset, revision);
        if !physical_plan.unchanged(
            &asset.key,
            revision,
            &physical,
            revisions.get(asset.key.as_str()),
            layout,
        )? {
            let mip_plans = source::upload_mips(asset, revision, profile.limits(), max_chunk);
            let mip_plans = match mip_plans {
                Ok(plans) => plans,
                // 不把合法BC派生上传失败伪装成checker或成功RGBA回退。
                Err(error)
                    if policies.encoding
                        != crate::production::MaterialTextureEncodingPolicy::Rgba8 =>
                {
                    return Err(CanvasRenderError::InvalidTextureEncoding {
                        texture_key: asset.key.clone(),
                        reason: format!("已选编码的mip上传计划失败：{error}"),
                    });
                }
                Err(error) if asset.mip_provenance.is_some() => {
                    return Err(CanvasRenderError::InvalidTextureMipProvenance {
                        texture_key: asset.key.clone(),
                        reason: format!("显式mip来源上传计划失败：{error}"),
                    });
                }
                Err(_) => {
                    rejected += 1;
                    actions.push(TextureAction::Remove(asset.key.clone()));
                    continue;
                }
            };
            if let Some(source) = physical_plan.alias(&asset.key, &physical, layout)? {
                actions.push(TextureAction::Alias {
                    key: asset.key.clone(),
                    revision,
                    source,
                });
            } else {
                new_capacity = checked_capacity_sum(new_capacity, layout.logical_bytes)?;
                for mip in &mip_plans {
                    staging_bytes = checked_capacity_sum(staging_bytes, mip.staging_bytes)?;
                }
                physical_plan.upload(&asset.key, physical.clone(), layout)?;
                actions.push(TextureAction::Upload {
                    index,
                    mips: mip_plans,
                    layout,
                    revision,
                    physical,
                });
            }
        }
        sampling_metadata.insert(asset.key.clone(), revision.sampling_metadata());
        if let Some(provenance) = revision.mip_provenance {
            mip_provenances.insert(asset.key.clone(), provenance);
        }
        residency_directory.push(directory::descriptor(&asset.key, revision));
        encoding_decisions.push(decision);
    }
    residency_directory.sort_unstable_by(|a, b| a.key.cmp(&b.key));
    encoding_decisions.sort_unstable_by(|a, b| a.key.cmp(&b.key));
    let physical_graph = physical_plan.graph(&residency_directory)?;
    let normal_moments = super::super::super::normal_moments::MomentPlan::new(
        current_moments,
        assets,
        &residency_directory,
        profile,
        max_chunk,
        base.mode,
        policies.normal_statistics,
    )?;
    new_capacity = checked_capacity_sum(new_capacity, normal_moments.new_bytes)?;
    staging_bytes = checked_capacity_sum(staging_bytes, normal_moments.staging_bytes)?;
    let expected_resource_count = physical_plan
        .resource_count
        .checked_add(normal_moments.resources)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    let expected_mip_levels = physical_plan
        .mip_levels
        .checked_add(normal_moments.mip_levels)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
    Ok(TextureUpdatePlan {
        normal_moments,
        actions,
        streaming_sources: None,
        live: last_indices.into_keys().map(str::to_owned).collect(),
        rejected,
        fallback_needed: base.fallback_needed,
        reservation: reserve(budget, new_capacity)?,
        expected_resource_count,
        expected_mip_levels,
        sampling_metadata,
        mip_provenances,
        residency_directory: residency_directory.into(),
        encoding_decisions: encoding_decisions.into(),
        staging_bytes,
        physical_graph,
    })
}
