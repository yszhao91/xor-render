//! 真RGBA16F来源、别名和joint预留先于任何GPU创建；恢复强制真实重录Copy。
use super::owner::{LightmapCache, LightmapOwner};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
        scene::{
            materials::lightmap::LightmapReceiverPlan,
            textures::{TexturePlanMode, plan::MipUploadPlan},
        },
    },
    production::{RenderAssetSnapshot, RenderLightmapAsset},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub(super) enum Admission {
    Ready(Arc<LightmapOwner>),
    New {
        source: RenderLightmapAsset,
        lease: Option<ResourceLease>,
    },
}
pub(in crate::canvas_wgpu) struct LightmapGpuPlan {
    pub(super) owners: HashMap<[u8; 32], Admission>,
    pub(super) bindings: Vec<(String, u64, [u8; 32])>,
    pub(in crate::canvas_wgpu) staging_bytes: u64,
}
impl LightmapGpuPlan {
    pub(in crate::canvas_wgpu::scene) fn new(
        current: Option<&LightmapCache>,
        assets: &RenderAssetSnapshot,
        receivers: &LightmapReceiverPlan,
        mode: TexturePlanMode,
        budget: &ResourceBudget,
        limits: &wgpu::Limits,
        max_chunk: u64,
    ) -> Result<Self, CanvasRenderError> {
        let mut owners = HashMap::new();
        let mut bindings = Vec::new();
        let mut needed = HashSet::new();
        let mut new_bytes = 0u64;
        let mut staging_bytes = 0u64;
        for key in receivers
            .demanded_keys()
            .filter(|key| needed.insert((*key).to_owned()))
        {
            let asset = assets.lightmap(key).expect("Ready目录借同asset快照");
            let digest = asset.content_id();
            if let Some((rev, old, _)) = current.and_then(|c| c.bindings.get(key)) {
                if *rev == asset.revision() && *old != digest {
                    return Err(CanvasRenderError::InvalidTextureEncoding {
                        texture_key: key.into(),
                        reason: "Lightmap同key/revision内容改变".into(),
                    });
                }
            }
            bindings.push((key.to_owned(), asset.revision(), digest));
            if owners.contains_key(&digest) {
                continue;
            }
            let reused = current
                .filter(|_| mode == TexturePlanMode::Normal)
                .and_then(|c| {
                    c.bindings
                        .values()
                        .find(|(_, d, o)| {
                            *d == digest
                                && o.source.width() == asset.width()
                                && o.source.height() == asset.height()
                        })
                        .map(|(_, _, o)| o.clone())
                });
            if let Some(owner) = reused {
                owners.insert(digest, Admission::Ready(owner));
                continue;
            }
            let bytes = u64::from(asset.width())
                .checked_mul(u64::from(asset.height()))
                .and_then(|n| n.checked_mul(8))
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            if bytes != asset.rgba16f_le().len() as u64 {
                return Err(CanvasRenderError::InvalidTextureEncoding {
                    texture_key: key.into(),
                    reason: "Lightmap prepared half与实际extent失配".into(),
                });
            }
            let upload = MipUploadPlan::new_with_format(
                [asset.width(), asset.height()],
                0,
                bytes,
                limits,
                max_chunk,
                wgpu::TextureFormat::Rgba16Float,
            )?;
            staging_bytes = staging_bytes
                .checked_add(upload.staging_bytes)
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            new_bytes = new_bytes
                .checked_add(bytes)
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            owners.insert(
                digest,
                Admission::New {
                    source: asset.clone(),
                    lease: None,
                },
            );
        }
        let mut reservation = budget.reserve(new_bytes).map_err(|error| match error {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "Lightmap与全部材质纹理活版本逻辑容量",
                requested_bytes: new_bytes,
                reserved_bytes: required_bytes.saturating_sub(new_bytes),
                max_bytes: limit_bytes,
            },
            _ => CanvasRenderError::TextureResourceCapacityOverflow,
        })?;
        for admission in owners.values_mut() {
            if let Admission::New { source, lease } = admission {
                *lease = Some(
                    reservation
                        .lease(u64::from(source.width()) * u64::from(source.height()) * 8)
                        .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?,
                );
            }
        }
        assert_eq!(reservation.remaining_bytes(), 0);
        Ok(Self {
            owners,
            bindings,
            staging_bytes,
        })
    }
}

impl LightmapGpuPlan {
    /// 仅本计划实际新Copy；Ready样本使用同一分配，不将候选假称读源。
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.staging_bytes
    }
}
