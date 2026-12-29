//! 辅助atlas只借当前同帧owner；跨帧读者必须由实际编码guard保留配对凭证。
use super::{AttachmentAllocation, AttachmentRole, FrameTargetLayout};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct AuxiliaryViews<'a> {
    pub depth_source: &'a wgpu::TextureView,
    pub normal_source: Option<&'a wgpu::TextureView>,
    pub id_source: Option<&'a wgpu::TextureView>,
    pub motion_source: Option<&'a wgpu::TextureView>,
    pub predicted_previous_depth_source: Option<&'a wgpu::TextureView>,
    pub depth_resolved: Option<&'a wgpu::TextureView>,
    pub normal_resolved: Option<&'a wgpu::TextureView>,
    pub id_resolved: Option<&'a wgpu::TextureView>,
    pub motion_resolved: Option<&'a wgpu::TextureView>,
    pub predicted_previous_depth_resolved: Option<&'a wgpu::TextureView>,
}
pub(in crate::canvas_wgpu) struct AuxiliaryTargets {
    depth_source: Arc<AttachmentAllocation>,
    normal_source: Option<Arc<AttachmentAllocation>>,
    id_source: Option<Arc<AttachmentAllocation>>,
    motion_source: Option<Arc<AttachmentAllocation>>,
    predicted_source: Option<Arc<AttachmentAllocation>>,
    split: Option<[Arc<AttachmentAllocation>; 2]>,
    deferred: Option<[Arc<AttachmentAllocation>; 2]>,
    wind_ids: Option<Arc<AttachmentAllocation>>,
    memo: Option<[Arc<AttachmentAllocation>; 3]>,
    depth: Option<Arc<AttachmentAllocation>>,
    normal: Option<Arc<AttachmentAllocation>>,
    id: Option<Arc<AttachmentAllocation>>,
    motion: Option<Arc<AttachmentAllocation>>,
    predicted: Option<Arc<AttachmentAllocation>>,
    leases: Vec<ResourceLease>,
    pub extent: [u32; 2],
    outputs: crate::canvas::CanvasAuxiliaryOutputs,
    sample_count: u32,
    temporal_aa: bool,
    pub(in crate::canvas_wgpu::scene) direct_history: bool,
    pub(in crate::canvas_wgpu::scene) direct_id: bool,
}
impl AuxiliaryTargets {
    pub(super) fn from_allocations(
        layout: FrameTargetLayout,
        allocated: &[(AttachmentRole, Arc<AttachmentAllocation>)],
    ) -> Option<Self> {
        if layout.auxiliary_outputs.is_empty() {
            return None;
        }
        #[cfg(debug_assertions)]
        if std::env::var_os("XOR_RENDER_SURFACE_FLOW").is_some() {
            let k = super::super::split_light::kernel::selected();
            eprintln!(
                "[SurfaceKernel] id={} visible={} pages={} foliage={}",
                layout.direct_id, k.visible, k.pages, k.foliage
            );
            eprintln!(
                "[SurfaceFlow] direct={} extent={}x{} attachments={}",
                layout.direct_history,
                layout.width,
                layout.height,
                layout.resource_count()
            );
        }
        let get = |role| {
            // 解析前与主图共用同一份逐样本深度。解析输出仍由独立单采样纹理持有。
            let role =
                if layout.shared_surface_depth() && role == AttachmentRole::AuxiliaryDepthSource {
                    AttachmentRole::Depth
                } else {
                    role
                };
            allocated
                .iter()
                .find(|(kind, _)| *kind == role)
                .map(|(_, owner)| owner.clone())
        };
        let owners = [
            AttachmentRole::AuxiliaryDepthSource,
            AttachmentRole::AuxiliaryNormalSource,
            AttachmentRole::AuxiliaryIdSource,
            AttachmentRole::AuxiliaryMotionSource,
            AttachmentRole::AuxiliaryPredictedDepthSource,
            AttachmentRole::AuxiliaryDepth,
            AttachmentRole::AuxiliaryNormal,
            AttachmentRole::AuxiliaryId,
            AttachmentRole::AuxiliaryMotion,
            AttachmentRole::AuxiliaryPredictedDepth,
        ];
        let memo = layout.surface_memo.then(|| {
            std::array::from_fn(|i| {
                get(AttachmentRole::SurfaceMemo(i as u8)).expect("三份同帧附件")
            })
        });
        let split = layout.split.then(|| {
            std::array::from_fn(|i| {
                get(AttachmentRole::SurfaceMemo(i as u8)).expect("两份辐亮度系数")
            })
        });
        let deferred = layout.deferred.then(|| {
            [2, 3].map(|i| get(AttachmentRole::SurfaceMemo(i)).expect("两份可见材质参数"))
        });
        let wind_ids = layout
            .wind_ids
            .then(|| get(AttachmentRole::WindVisibility).expect("风动可见性已准入"));
        let leases = owners
            .into_iter()
            .filter_map(get)
            .chain(memo.iter().flatten().cloned())
            .chain(split.iter().flatten().cloned())
            .chain(deferred.iter().flatten().cloned())
            .chain(wind_ids.iter().cloned())
            .map(|owner| owner.lease().clone())
            .collect();
        Some(Self {
            depth_source: get(AttachmentRole::AuxiliaryDepthSource).expect("辅助请求总有源深度"),
            normal_source: get(AttachmentRole::AuxiliaryNormalSource),
            id_source: get(if layout.direct_id {
                AttachmentRole::AuxiliaryId
            } else {
                AttachmentRole::AuxiliaryIdSource
            }),
            motion_source: get(if layout.direct_history {
                AttachmentRole::AuxiliaryMotion
            } else {
                AttachmentRole::AuxiliaryMotionSource
            }),
            predicted_source: get(if layout.direct_history {
                AttachmentRole::AuxiliaryPredictedDepth
            } else {
                AttachmentRole::AuxiliaryPredictedDepthSource
            }),
            depth: get(AttachmentRole::AuxiliaryDepth),
            normal: get(AttachmentRole::AuxiliaryNormal),
            id: get(AttachmentRole::AuxiliaryId),
            motion: get(AttachmentRole::AuxiliaryMotion),
            predicted: get(AttachmentRole::AuxiliaryPredictedDepth),
            leases,
            memo,
            split,
            deferred,
            wind_ids,
            extent: [layout.width, layout.height],
            outputs: layout.auxiliary_outputs,
            sample_count: layout.scene_sample_count,
            temporal_aa: layout.temporal_aa,
            direct_history: layout.direct_history,
            direct_id: layout.direct_id,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn wind_ids(&self) -> Option<&wgpu::TextureView> {
        self.wind_ids.as_ref().map(|t| t.view())
    }
    pub(in crate::canvas_wgpu::scene) fn deferred(&self) -> Option<[&wgpu::TextureView; 2]> {
        self.deferred
            .as_ref()
            .map(|a| a.each_ref().map(|b| b.view()))
    }
    pub(in crate::canvas_wgpu::scene) fn split(&self) -> Option<[&wgpu::TextureView; 2]> {
        self.split.as_ref().map(|a| a.each_ref().map(|b| b.view()))
    }
    pub(in crate::canvas_wgpu::scene) fn memo(
        &self,
    ) -> Option<[(&wgpu::TextureView, &ResourceLease); 3]> {
        self.memo
            .as_ref()
            .map(|a| a.each_ref().map(|b| (b.view(), b.lease())))
    }
    pub(in crate::canvas_wgpu) fn views(&self) -> super::AuxiliaryViews<'_> {
        AuxiliaryViews {
            depth_source: self.depth_source.view(),
            normal_source: self.normal_source.as_ref().map(|owner| owner.view()),
            id_source: self.id_source.as_ref().map(|owner| owner.view()),
            motion_source: self.motion_source.as_ref().map(|owner| owner.view()),
            predicted_previous_depth_source: self
                .predicted_source
                .as_ref()
                .map(|owner| owner.view()),
            depth_resolved: self.depth.as_ref().map(|owner| owner.view()),
            normal_resolved: self.normal.as_ref().map(|owner| owner.view()),
            id_resolved: self.id.as_ref().map(|owner| owner.view()),
            motion_resolved: self.motion.as_ref().map(|owner| owner.view()),
            predicted_previous_depth_resolved: self.predicted.as_ref().map(|owner| owner.view()),
        }
    }
    pub(in crate::canvas_wgpu) fn resource_leases(&self) -> &[ResourceLease] {
        &self.leases
    }
    pub(in crate::canvas_wgpu) fn matches(
        &self,
        outputs: crate::canvas::CanvasAuxiliaryOutputs,
    ) -> bool {
        self.outputs == outputs
    }
    pub(in crate::canvas_wgpu) fn matches_temporal(
        &self,
        outputs: crate::canvas::CanvasAuxiliaryOutputs,
        temporal_aa: bool,
    ) -> bool {
        self.matches(outputs) && self.temporal_aa == temporal_aa
    }
    /// 内部预测旧深度只来自真实previous clip，不公开成作者AOV。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn predicted_previous_depth(
        &self,
    ) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
        pair(&self.predicted)
    }
    pub(in crate::canvas_wgpu) fn sample_count(&self) -> u32 {
        self.sample_count
    }
    pub(in crate::canvas_wgpu) fn logical_bytes(&self) -> u64 {
        self.leases.iter().map(ResourceLease::bytes).sum()
    }
    pub(in crate::canvas_wgpu) fn depth(&self) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
        pair(&self.depth)
    }
    pub(in crate::canvas_wgpu) fn normal_roughness(
        &self,
    ) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
        pair(&self.normal)
    }
    pub(in crate::canvas_wgpu) fn object_id(&self) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
        pair(&self.id)
    }
    /// 当前同帧motion解析owner；与Texture/View同时借配对费用由原leases守卫保留。
    pub(in crate::canvas_wgpu) fn motion_vectors(
        &self,
    ) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
        pair(&self.motion)
    }
    pub(in crate::canvas_wgpu) fn allocation(
        &self,
        role: AttachmentRole,
    ) -> Option<&AttachmentAllocation> {
        match role {
            AttachmentRole::AuxiliaryDepthSource => Some(&self.depth_source),
            AttachmentRole::AuxiliaryNormalSource => self.normal_source.as_deref(),
            AttachmentRole::AuxiliaryIdSource => self.id_source.as_deref(),
            AttachmentRole::AuxiliaryMotionSource => self.motion_source.as_deref(),
            AttachmentRole::AuxiliaryPredictedDepthSource => self.predicted_source.as_deref(),
            AttachmentRole::AuxiliaryDepth => self.depth.as_deref(),
            AttachmentRole::AuxiliaryNormal => self.normal.as_deref(),
            AttachmentRole::AuxiliaryId => self.id.as_deref(),
            AttachmentRole::AuxiliaryMotion => self.motion.as_deref(),
            AttachmentRole::AuxiliaryPredictedDepth => self.predicted.as_deref(),
            AttachmentRole::WindVisibility => self.wind_ids.as_deref(),
            AttachmentRole::SurfaceMemo(i) => self
                .memo
                .as_ref()
                .and_then(|a| a.get(i as usize))
                .or_else(|| self.split.as_ref()?.get(i as usize))
                .or_else(|| self.deferred.as_ref()?.get(usize::from(i.checked_sub(2)?)))
                .map(AsRef::as_ref),
            _ => None,
        }
    }
}
fn pair(owner: &Option<Arc<AttachmentAllocation>>) -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
    owner.as_ref().map(|owner| (owner.texture(), owner.view()))
}
