//! 冷验证、同作者尾选择、两plane费用/暂存联合计划；尚未创建任何GPU资源。
pub(in crate::canvas_wgpu::scene::textures) mod validation;
use super::owner::{MomentCache, MomentRevision};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        scene::textures::{
            TextureDeviceProfile, TexturePlanMode, TextureResidencyDescriptor, plan::MipUploadPlan,
        },
    },
    production::{MaterialGraphNormalMoment, RenderAssetSnapshot},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub(in crate::canvas_wgpu::scene::textures) struct MomentUpload {
    pub key: String,
    pub chain: Arc<xor_asset::NormalMomentChain>,
    pub revision: MomentRevision,
    pub mips: [Vec<MipUploadPlan>; 2],
}
pub(in crate::canvas_wgpu::scene::textures) struct MomentPlan {
    pub enabled: bool,
    pub bank_needed: bool,
    pub actions: Vec<MomentUpload>,
    pub live: HashSet<String>,
    pub flags: HashMap<String, u32>,
    pub directory: Arc<[MaterialGraphNormalMoment]>,
    pub new_bytes: u64,
    pub staging_bytes: u64,
    pub resources: u32,
    pub mip_levels: u32,
}
impl MomentPlan {
    pub(in crate::canvas_wgpu::scene::textures) fn new(
        current: Option<&MomentCache>,
        assets: &RenderAssetSnapshot,
        author: &[TextureResidencyDescriptor],
        profile: &TextureDeviceProfile,
        max_chunk: u64,
        mode: TexturePlanMode,
        enabled: bool,
    ) -> Result<Self, CanvasRenderError> {
        let mut plan = Self {
            enabled,
            bank_needed: false,
            actions: Vec::new(),
            live: HashSet::new(),
            flags: HashMap::new(),
            directory: Arc::from([]),
            new_bytes: 0,
            staging_bytes: 0,
            resources: 0,
            mip_levels: 0,
        };
        // 缺/坏侧载分开；即使旧模式不加载，真实Some仍冷校验而不能伪装Absent。
        let sources = validation::validate_sources(assets)?;
        if !enabled {
            return Ok(plan);
        }
        plan.bank_needed = current.is_none_or(|c| c.bank.is_none())
            || mode == TexturePlanMode::AuthoritativeRebuild;
        plan.resources = 2;
        plan.mip_levels = 2;
        if plan.bank_needed {
            plan.new_bytes = 16;
            plan.staging_bytes = MipUploadPlan::new_with_format(
                [1, 1],
                0,
                8,
                profile.limits(),
                max_chunk,
                wgpu::TextureFormat::Rgba16Float,
            )?
            .staging_bytes
            .checked_mul(2)
            .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
        }
        let capacity = sources.len();
        plan.actions
            .try_reserve(capacity)
            .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
        plan.live
            .try_reserve(capacity)
            .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
        plan.flags
            .try_reserve(capacity)
            .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
        let mut directory = Vec::new();
        directory
            .try_reserve_exact(capacity)
            .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
        let authors = author
            .iter()
            .map(|texture| (texture.key.as_str(), texture))
            .collect::<HashMap<_, _>>();
        for source in sources.values() {
            let Some(texture) = authors.get(source.texture_key.as_str()) else {
                continue;
            };
            // 作者无效/移除则不绑定孤立统计；合法来源必须同修订和真实尾。
            let descriptor = MaterialGraphNormalMoment {
                texture_key: source.texture_key.clone(),
                texture_revision: source.texture_revision,
                first_source_mip: texture.first_source_mip,
                extent: texture.extent,
                mip_count: texture.mip_count,
                moments_digest: source.chain.provenance.moments_digest,
            };
            let flags = validation::gpu_flags(&source.chain);
            let revision = MomentRevision {
                descriptor: descriptor.clone(),
                flags,
            };
            let bytes = descriptor
                .logical_plane_bytes()
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            plan.resources = plan
                .resources
                .checked_add(2)
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            plan.mip_levels = plan
                .mip_levels
                .checked_add(
                    texture
                        .mip_count
                        .checked_mul(2)
                        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?,
                )
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            plan.live.insert(source.texture_key.clone());
            plan.flags.insert(source.texture_key.clone(), flags);
            let reused = mode == TexturePlanMode::Normal
                && current
                    .and_then(|c| c.pairs.get(&source.texture_key))
                    .is_some_and(|pair| pair.revision.as_ref() == Some(&revision));
            if !reused {
                plan.new_bytes = plan
                    .new_bytes
                    .checked_add(
                        bytes
                            .checked_mul(2)
                            .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?,
                    )
                    .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
                let tail = source
                    .chain
                    .mips
                    .get(texture.first_source_mip as usize..)
                    .filter(|tail| tail.len() == texture.mip_count as usize)
                    .ok_or_else(|| CanvasRenderError::InvalidTextureEncoding {
                        texture_key: source.texture_key.clone(),
                        reason: "统计链没有作者实际选中的完整尾".into(),
                    })?;
                let mut plane_plans: [Vec<MipUploadPlan>; 2] = [Vec::new(), Vec::new()];
                for (plane, plans) in plane_plans.iter_mut().enumerate() {
                    plans
                        .try_reserve_exact(tail.len())
                        .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
                    for (level, mip) in tail.iter().enumerate() {
                        let data = if plane == 0 {
                            &mip.mean_qxx
                        } else {
                            &mip.qyy_cross
                        };
                        let mip_plan = MipUploadPlan::new_with_format(
                            texture.extent,
                            level as u32,
                            data.len() as u64,
                            profile.limits(),
                            max_chunk,
                            wgpu::TextureFormat::Rgba16Float,
                        )?;
                        plan.staging_bytes = plan
                            .staging_bytes
                            .checked_add(mip_plan.staging_bytes)
                            .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
                        plans.push(mip_plan);
                    }
                }
                plan.actions.push(MomentUpload {
                    key: source.texture_key.clone(),
                    chain: source.chain.clone(),
                    revision,
                    mips: plane_plans,
                });
            }
            directory.push(descriptor);
        }
        directory.sort_unstable_by(|a, b| a.texture_key.cmp(&b.texture_key));
        if let Some(current) = current.filter(|c| c.directory.as_ref() == directory.as_slice()) {
            plan.directory = current.directory.clone();
        } else {
            plan.directory = directory.into();
        }
        Ok(plan)
    }
}
