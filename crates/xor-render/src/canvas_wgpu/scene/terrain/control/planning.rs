//! 同帧纯计划只借不可变Data；失败整批退款、旧owner不变，不重新生成高度/细法线。
use super::{source::invalid, ControlSourceKey, ControlTextureOwner};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    scene::{materials::budget_error, textures::MipUploadPlan},
    uploads::FrameUploads,
    CanvasRenderError,
};
use std::{collections::HashMap, sync::Arc};
pub(in crate::canvas_wgpu::scene) struct ControlRequest {
    pub key: ControlSourceKey,
    pub source: Arc<xor_asset::TerrainControlPayload>,
    pub previous: Option<Arc<ControlTextureOwner>>,
    pub ready: Option<Arc<ControlTextureOwner>>,
}
enum Admission {
    Ready(Arc<ControlTextureOwner>),
    Reserved {
        source: Arc<xor_asset::TerrainControlPayload>,
        pages: super::pages::Pages,
        lease: ResourceLease,
    },
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct ControlPlan {
    sources: HashMap<ControlSourceKey, Admission>,
    staging: u64,
    graph: Arc<[super::ControlGraphEntry]>,
}
impl ControlPlan {
    pub(in crate::canvas_wgpu::scene) fn plan(
        requests: Vec<ControlRequest>,
        budget: &ResourceBudget,
        limits: &wgpu::Limits,
    ) -> Result<Self, CanvasRenderError> {
        if !requests.is_empty() {
            for (limit, required, available) in [
                (
                    "max_bindings_per_bind_group",
                    53,
                    u64::from(limits.max_bindings_per_bind_group),
                ),
                (
                    "max_sampled_textures_per_shader_stage",
                    8,
                    u64::from(limits.max_sampled_textures_per_shader_stage),
                ),
            ] {
                if available < required {
                    return Err(CanvasRenderError::UnsupportedMaterialSampling {
                        limit,
                        required,
                        available,
                    });
                }
            }
        }
        let mut result = Self::default();
        for request in &requests {
            if !request.key.validates(&request.source) {
                return Err(invalid("Control来源/完整摘要/尺寸/版本不匹配"));
            }
            if let Some(owner) = &request.ready {
                if owner.key != request.key {
                    return Err(invalid("Control旧Ready owner不属于本次来源"));
                }
                result
                    .sources
                    .entry(request.key.clone())
                    .or_insert_with(|| Admission::Ready(owner.clone()));
            }
        }
        for request in requests {
            if result.sources.contains_key(&request.key) {
                continue;
            }
            let bytes = request.source.logical_bytes();
            let mip = MipUploadPlan::new_with_format(
                request.key.dimensions,
                0,
                bytes,
                limits,
                limits.max_buffer_size.min(16 << 20) / 4 * 4,
                wgpu::TextureFormat::Rgba8Unorm,
            )?;
            let old = request.previous.filter(|owner| {
                owner.key.asset_key == request.key.asset_key
                    && owner.key.version == request.key.version
                    && owner.key.dimensions == request.key.dimensions
            });
            let pages =
                super::pages::Pages::plan(old, request.source.rgba(), request.key.dimensions);
            // 全宽行的 stride 恒定。GPU 内复制不占用 CPU 暂存，所有脏区共享原行对齐。
            let dirty = pages.dirty_rows();
            if dirty == 0 {
                let owner = pages.previous.expect("全命中必须有同布局来源");
                let alias = owner.rebind(request.key.clone(), request.source);
                result.sources.insert(request.key, Admission::Ready(alias));
                continue;
            }
            let clean = request.key.dimensions[1] - dirty;
            let staging = mip.staging_bytes - u64::from(clean) * u64::from(mip.stride);
            result.staging = result
                .staging
                .checked_add(staging)
                .ok_or_else(|| invalid("Control暂存合计溢出"))?;
            let mut reservation = budget.reserve(bytes).map_err(|e| budget_error(e, bytes))?;
            let lease = reservation
                .lease(bytes)
                .map_err(|e| budget_error(e, bytes))?;
            result.sources.insert(
                request.key,
                Admission::Reserved {
                    source: request.source,
                    pages,
                    lease,
                },
            );
        }
        let mut graph = result
            .sources
            .iter()
            .map(|(key, entry)| match entry {
                Admission::Ready(owner) => super::ControlGraphEntry::ready(owner),
                Admission::Reserved { .. } => super::ControlGraphEntry::planned(key),
            })
            .collect::<Vec<_>>();
        graph.sort_unstable_by(|a, b| a.texture.key.cmp(&b.texture.key));
        result.graph = graph.into();
        Ok(result)
    }
    pub(in crate::canvas_wgpu) fn graph(&self) -> &Arc<[super::ControlGraphEntry]> {
        &self.graph
    }
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> u64 {
        self.staging
    }
    pub(in crate::canvas_wgpu::scene) fn commit(
        self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> HashMap<ControlSourceKey, Arc<ControlTextureOwner>> {
        self.sources
            .into_iter()
            .map(|(key, admission)| {
                let owner = match admission {
                    Admission::Ready(owner) => owner,
                    Admission::Reserved {
                        source,
                        pages,
                        lease,
                    } => ControlTextureOwner::create(
                        device,
                        key.clone(),
                        source,
                        pages,
                        lease,
                        encoder,
                        uploads,
                    ),
                };
                (key, owner)
            })
            .collect()
    }
}
