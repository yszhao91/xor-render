//! 有限真实Texture缓存；闲置缓存也收费，绝不预支在途或旧绑定的未来退款。
use super::{AttachmentAllocation, AttachmentKey};
use crate::canvas_wgpu::resource_budget::{
    ResourceBudget, ResourceBudgetError, ResourceReservation,
};
use std::sync::Arc;

const MAX_RECORDS: usize = 64;

#[derive(Debug, Default)]
pub(in crate::canvas_wgpu) struct AttachmentPool {
    entries: Vec<Arc<AttachmentAllocation>>,
    created: u64,
    reused: u64,
    evicted: u64,
}
/// 有限目录统计；缓存owner仍全额计费，不能当作已释放显存。
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::canvas_wgpu) struct AttachmentPoolSnapshot {
    pub cached_textures: u32,
    pub idle_textures: u32,
    pub cached_bytes: u64,
    pub idle_bytes: u64,
    pub created_textures: u64,
    pub reused_textures: u64,
    pub evicted_textures: u64,
}
impl AttachmentPool {
    pub(super) fn select(
        &self,
        key: AttachmentKey,
        zero: bool,
    ) -> Option<Arc<AttachmentAllocation>> {
        self.entries
            .iter()
            .find(|owner| {
                owner.key == key
                    && owner.immutable_zero == zero
                    && (zero || AttachmentAllocation::is_idle(owner))
            })
            .cloned()
    }
    pub(super) fn insert(&mut self, owner: &Arc<AttachmentAllocation>) {
        if self.entries.iter().any(|entry| Arc::ptr_eq(entry, owner)) {
            return;
        }
        if self.entries.len() == MAX_RECORDS {
            if let Some(index) = self.entries.iter().position(AttachmentAllocation::is_idle) {
                self.entries.remove(index);
                self.evicted = self.evicted.saturating_add(1);
            } else {
                // 忙碌记录不能重用；本次资源仍由当前附件/命令持有并收费，只不留池缓存。
                return;
            }
        }
        self.entries.push(owner.clone());
    }
    /// 帧附件、运动数据和颜色历史共享同一账本。仅容量不足时回收池独占的纹理，
    /// 再按实际释放的费用重试一次。已选中或仍在途的附件始终持有引用。
    pub(in crate::canvas_wgpu::scene) fn reserve(
        &mut self,
        budget: &ResourceBudget,
        bytes: u64,
    ) -> Result<ResourceReservation, ResourceBudgetError> {
        match budget.reserve_existing(bytes) {
            Err(ResourceBudgetError::Capacity { .. }) => {
                self.evict_idle();
                budget.reserve(bytes)
            }
            result => result,
        }
    }
    /// 仅在新准入不足时执行安全GC；不改变任何active资源或业务权威状态。
    fn evict_idle(&mut self) {
        let before = self.entries.len();
        self.entries
            .retain(|owner| !AttachmentAllocation::is_idle(owner));
        self.evicted = self
            .evicted
            .saturating_add((before - self.entries.len()) as u64);
    }
    pub(super) fn record_allocation(&mut self, created: bool) {
        if created {
            self.created = self.created.saturating_add(1);
        } else {
            self.reused = self.reused.saturating_add(1);
        }
    }
    /// 最多64记录的固定工作量；稳态不遍历场景或创建统计Vec。
    pub(in crate::canvas_wgpu) fn snapshot(&self) -> super::AttachmentPoolSnapshot {
        let mut out = AttachmentPoolSnapshot {
            cached_textures: self.entries.len() as u32,
            created_textures: self.created,
            reused_textures: self.reused,
            cached_bytes: self.cached_bytes(),
            idle_bytes: self.idle_bytes(),
            ..Default::default()
        };
        out.evicted_textures = self.evicted;
        for owner in &self.entries {
            if AttachmentAllocation::is_idle(owner) {
                out.idle_textures += 1;
            }
        }
        out
    }
    pub(in crate::canvas_wgpu) fn cached_bytes(&self) -> u64 {
        self.entries.iter().map(|owner| owner.lease().bytes()).sum()
    }
    pub(in crate::canvas_wgpu) fn idle_bytes(&self) -> u64 {
        self.entries
            .iter()
            .filter(|owner| AttachmentAllocation::is_idle(owner))
            .map(|owner| owner.lease().bytes())
            .sum()
    }
}
