//! 降级材质Uniform在整帧业务提交前一次准入；缓存命中和Storage别名不重复收费。
use super::{
    sampling::{SamplingKey, SamplingOwner},
    MaterialBindingKey, MaterialGpuCache,
};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    scene::mesh::SceneBatch,
    CanvasRenderError,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// 每个待新建绑定持有独立参数结构分配身份；丢弃计划自动归还全部额度。
pub(in crate::canvas_wgpu) struct MaterialBindingPlan {
    pub(super) named: Option<super::named::BankPlan>,
    pub(in crate::canvas_wgpu::scene) normals: super::super::terrain::surface_normals::NormalPlan,
    pub(super) normal_owners: HashMap<
        super::super::terrain::surface_normals::NormalBindingKey,
        Arc<super::super::terrain::surface_normals::NormalBindingOwner>,
    >,
    pub(in crate::canvas_wgpu::scene) controls: super::super::terrain::control::ControlPlan,
    pub(super) control_owners: HashMap<
        super::super::terrain::control::ControlSourceKey,
        Arc<super::super::terrain::control::ControlTextureOwner>,
    >,
    storage: bool,
    force_rebuild: bool,
    uniforms: HashMap<MaterialBindingKey, ResourceLease>,
    sampling_keys: HashMap<MaterialBindingKey, SamplingKey>,
    sampling: HashMap<SamplingKey, SamplingAdmission>,
    sampling_layout: Arc<[[u32; 72]]>,
    pub(super) coating: super::coating::CoatBindingPlan,
    pub(super) specular: super::specular::SpecBindingPlan,
    pub(super) glass: super::glass::GlassBindingPlan,
    pub(super) layers: super::surface_layers::LayerBindingPlan,
}

enum SamplingAdmission {
    Reserved(Option<ResourceLease>),
    Ready(Arc<SamplingOwner>),
}

mod admission;
mod plan;

impl MaterialBindingPlan {
    pub(in crate::canvas_wgpu::scene) fn plan_named(
        &mut self,
        cache: Option<&MaterialGpuCache>,
        cells: Arc<[[u32; 4]]>,
        storage: bool,
        budget: &ResourceBudget,
        limits: &wgpu::Limits,
    ) -> Result<(), CanvasRenderError> {
        self.named = None;
        self.named = Some(super::named::BankPlan::prepare(
            cache.and_then(|c| c.named.as_ref()),
            cells,
            storage,
            budget,
            limits,
        )?);
        Ok(())
    }
    pub(in crate::canvas_wgpu) fn named_graph(&self) -> Option<(u64, u64, bool)> {
        self.named.as_ref().map(|p| p.graph())
    }
    pub(in crate::canvas_wgpu::scene) fn named_staging_bytes(&self) -> u64 {
        self.named.as_ref().map_or(0, |p| p.staging_bytes())
    }
    pub(in crate::canvas_wgpu::scene) fn commit_named(
        &mut self,
        cache: &mut MaterialGpuCache,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) -> u64 {
        let Some(plan) = self.named.take() else {
            return 0;
        };
        let bytes = plan.staging_bytes();
        let next = plan.commit(device, encoder, uploads);
        cache.named = Some(next);
        bytes
    }
    pub(in crate::canvas_wgpu::scene) fn commit_normals(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) -> u64 {
        let commit = std::mem::take(&mut self.normals).commit(device, encoder, uploads);
        self.normal_owners = commit.owners;
        self.control_owners = std::mem::take(&mut self.controls).commit(device, encoder, uploads);
        commit.matrix_upload_bytes
    }
    pub(super) fn has_uniform(&self, key: &MaterialBindingKey) -> bool {
        self.uniforms.contains_key(key)
    }
    /// 未来纯目录只描述288B内容，不将预留凭证伪装成已经创建的GPU身份。
    pub(in crate::canvas_wgpu::scene) fn sampling_layout(&self) -> &Arc<[[u32; 72]]> {
        &self.sampling_layout
    }

    pub(in crate::canvas_wgpu) fn coating_layout(&self) -> &Arc<[[u32; 44]]> {
        self.coating.layout()
    }

    pub(in crate::canvas_wgpu) fn specular_layout(&self) -> &Arc<[[u32; 32]]> {
        self.specular.layout()
    }
    pub(super) fn storage(&self) -> bool {
        self.storage
    }
    pub(super) fn force_rebuild(&self) -> bool {
        self.force_rebuild
    }
    pub(super) fn take_uniform(&mut self, key: &MaterialBindingKey) -> ResourceLease {
        self.uniforms
            .remove(key)
            .expect("实际新增Uniform必须已在同一材质计划准入")
    }
    pub(super) fn sampling_key(&self, key: &MaterialBindingKey) -> SamplingKey {
        self.sampling_keys[key]
    }
    pub(super) fn take_sampling(
        &mut self,
        key: &MaterialBindingKey,
        device: &wgpu::Device,
    ) -> (Arc<SamplingOwner>, u64) {
        let admission = self.sampling.get_mut(&self.sampling_keys[key]).unwrap();
        match admission {
            SamplingAdmission::Ready(owner) => (owner.clone(), 0),
            SamplingAdmission::Reserved(lease) => {
                let owner =
                    SamplingOwner::create(device, self.sampling_keys[key], lease.take().unwrap());
                *admission = SamplingAdmission::Ready(owner.clone());
                (owner, 288)
            }
        }
    }
    pub(super) fn assert_consumed(&self) {
        assert!(
            self.uniforms.is_empty()
                && self
                    .sampling
                    .values()
                    .all(|entry| matches!(entry, SamplingAdmission::Ready(_))),
            "获准Uniform计划不能留下未创建的实际绑定"
        );
    }
}

pub(in crate::canvas_wgpu::scene) fn budget_error(
    error: ResourceBudgetError,
    bytes: u64,
) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "场景对象/材质/边界的所有活版本逻辑容量",
            requested_bytes: bytes,
            reserved_bytes: required_bytes.saturating_sub(bytes),
            max_bytes: limit_bytes,
        },
        _ => CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "降级材质Uniform容量算术",
            required_bytes: u64::MAX,
            max_bytes: u64::MAX - 1,
        },
    }
}

#[cfg(test)]
mod tests;
