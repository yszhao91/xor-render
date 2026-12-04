//! 精确静态阴影签名与成功GPU提交后的跨帧发布。
mod policy;
mod signature;
use super::{shadow_families::ShadowFamilyKey, SceneRenderer};
pub(super) use policy::{bypass_reason, ShadowCacheBypass};
use std::sync::{Arc, Mutex};
use xor_gpu::{GpuContext, GpuFrameParticipant, GpuFrameSubmission, GpuFrameSubmitError};

/// 阴影绘制依赖的作者修订及真实目标分配；浮点矩阵以原始位精确比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ShadowCacheSignature {
    pub scene_revision: u64,
    pub asset_revision: u64,
    pub texture_revision: u64,
    pub texture_residency_revision: u64,
    pub world_origin: [u64; 3],
    pub family_key: ShadowFamilyKey,
    pub family_slot: u32,
    pub target_allocation: u64,
    pub resolution: u32,
    pub cascade_count: u32,
    pub shadow_depth_bias: i32,
    pub view_id: String,
    pub view_slot: u32,
    pub view_rect: [u32; 4],
    pub camera_cut_revision: u64,
    pub camera_mask: u32,
    pub camera_view_projection: [u32; 16],
    pub lod_active: bool,
    pub hlod_cut: [u8; 32],
    pub layers: Vec<ShadowLayerSignature>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ShadowLayerSignature {
    pub matrix: Option<[u32; 16]>,
    pub caster_mask: u32,
    pub camera_mask: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ShadowCacheStats {
    pub hits: u32,
    pub misses: u32,
    pub dynamic_bypasses: u32,
    pub unstable_texture_bypasses: u32,
}

#[derive(Default)]
struct SubmittedShadowCache {
    signatures: Vec<ShadowCacheSignature>,
    sequence: Option<u64>,
    stats: ShadowCacheStats,
    texture_residency_revision: u64,
    texture_residency_dirty: bool,
}

/// Arc身份同时是共同帧owner；提交参与者持它，取消帧只会Drop候选。
pub(in crate::canvas_wgpu) struct ShadowCacheOwner {
    submitted: Mutex<SubmittedShadowCache>,
}

impl Default for ShadowCacheOwner {
    fn default() -> Self {
        Self {
            submitted: Mutex::new(SubmittedShadowCache::default()),
        }
    }
}

impl ShadowCacheOwner {
    fn texture_state(&self) -> (u64, bool) {
        let submitted = self
            .submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            submitted.texture_residency_revision,
            submitted.texture_residency_dirty,
        )
    }

    fn invalidate_texture_state(&self) {
        let mut submitted = self
            .submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        submitted.texture_residency_revision = submitted.texture_residency_revision.wrapping_add(1);
        submitted.texture_residency_dirty = true;
    }

    fn note_texture_promotion(&self) {
        let mut submitted = self
            .submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !submitted.texture_residency_dirty {
            submitted.texture_residency_revision =
                submitted.texture_residency_revision.wrapping_add(1);
            submitted.texture_residency_dirty = true;
        }
    }

    pub(super) fn contains(&self, signature: &ShadowCacheSignature) -> bool {
        self.submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .signatures
            .iter()
            .any(|entry| entry == signature)
    }

    pub(super) fn participant(
        self: &Arc<Self>,
        candidate: ShadowCacheCandidate,
    ) -> Box<dyn GpuFrameParticipant> {
        Box::new(ShadowCacheParticipant {
            owner: Arc::clone(self),
            candidate,
        })
    }

    #[cfg(test)]
    pub(super) fn snapshot(&self) -> (Vec<ShadowCacheSignature>, Option<u64>, ShadowCacheStats) {
        let submitted = self
            .submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            submitted.signatures.clone(),
            submitted.sequence,
            submitted.stats,
        )
    }
}

#[derive(Default)]
pub(super) struct ShadowCacheCandidate {
    pub signatures: Vec<ShadowCacheSignature>,
    pub stats: ShadowCacheStats,
    texture_epoch_to_clear: Option<u64>,
}

struct ShadowCacheParticipant {
    owner: Arc<ShadowCacheOwner>,
    candidate: ShadowCacheCandidate,
}

impl GpuFrameParticipant for ShadowCacheParticipant {
    fn prepare(
        &mut self,
        _context: &Arc<GpuContext>,
        _prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError> {
        // 阴影命令已在主encoder内完成；prepare不触碰缓存或GPU资源。
        Ok(())
    }

    fn submitted(self: Box<Self>, receipt: &GpuFrameSubmission) {
        let mut submitted = self
            .owner
            .submitted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        submitted.signatures = self.candidate.signatures;
        submitted.sequence = Some(receipt.sequence());
        submitted.stats = self.candidate.stats;
        if self
            .candidate
            .texture_epoch_to_clear
            .is_some_and(|revision| revision == submitted.texture_residency_revision)
        {
            submitted.texture_residency_dirty = false;
        }
    }
}

/// 单一帧冻结的来源修订；任何动态或纹理驻留不稳定状态都会关闭复用。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct ShadowCacheFrame {
    pub scene_revision: u64,
    pub asset_revision: u64,
    pub texture_revision: u64,
    pub texture_residency_revision: u64,
    pub world_origin: [u64; 3],
    pub textures_stable: bool,
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn shadow_cache_owner(&self) -> Arc<ShadowCacheOwner> {
        Arc::clone(&self.shadow_cache_owner)
    }

    pub(in crate::canvas_wgpu) fn begin_shadow_cache_frame(
        &mut self,
        tracked: bool,
        renderable: bool,
        mut frame: ShadowCacheFrame,
    ) {
        self.pending_shadow_cache = None;
        let (texture_residency_revision, texture_state_dirty) =
            self.shadow_cache_owner.texture_state();
        frame.texture_residency_revision = texture_residency_revision;
        frame.textures_stable &= !texture_state_dirty;
        self.shadow_cache_frame = (tracked && renderable).then_some(frame);
        if tracked && renderable {
            self.pending_shadow_cache = Some(ShadowCacheCandidate {
                texture_epoch_to_clear: texture_state_dirty.then_some(texture_residency_revision),
                ..Default::default()
            });
        }
    }

    pub(in crate::canvas_wgpu) fn invalidate_shadow_texture_state(&self) {
        self.shadow_cache_owner.invalidate_texture_state();
    }

    pub(in crate::canvas_wgpu) fn note_shadow_texture_promotion(&self) {
        self.shadow_cache_owner.note_texture_promotion();
    }

    pub(in crate::canvas_wgpu) fn take_shadow_cache_participant(
        &mut self,
    ) -> Option<Box<dyn GpuFrameParticipant>> {
        self.pending_shadow_cache
            .take()
            .map(|candidate| self.shadow_cache_owner.participant(candidate))
    }
}

#[cfg(test)]
#[path = "shadow_cache/tests.rs"]
mod tests;
