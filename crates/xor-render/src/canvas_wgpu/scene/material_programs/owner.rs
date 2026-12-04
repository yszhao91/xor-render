//! 作者PSO的数量票据；当前/候选/已编码读者共同使用原optional限额。
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};
use xor_asset::CompiledMaterialProgram;

#[derive(Default, Clone)]
pub(in crate::canvas_wgpu) struct ProgramCounter(Arc<AtomicU32>);

pub(in crate::canvas_wgpu) struct ProgramCapacityLease {
    counter: ProgramCounter,
    count: u32,
}

impl ProgramCounter {
    pub(in crate::canvas_wgpu) fn live(&self) -> u32 {
        self.0.load(Ordering::Acquire)
    }
    /// 原ProgramBudget仍观察一次准入；此票据防旧消费者和候选被先退款。
    pub(in crate::canvas_wgpu) fn reserve(
        &self,
        other_prepared: u32,
        requested: u32,
        limit: u32,
    ) -> Result<ProgramCapacityLease, CanvasRenderError> {
        let mut live = self.live();
        loop {
            let prepared = other_prepared.checked_add(live);
            let total = prepared.and_then(|p| p.checked_add(requested));
            if total.is_none_or(|n| n > limit) {
                return Err(CanvasRenderError::SceneProgramBudgetExceeded {
                    prepared_pipelines: prepared.unwrap_or(u32::MAX),
                    requested_pipelines: requested,
                    max_pipelines: limit,
                });
            }
            let next = live.checked_add(requested).expect("原额度已校验u32算术");
            match self
                .0
                .compare_exchange_weak(live, next, Ordering::AcqRel, Ordering::Acquire)
            {
                Ok(_) => {
                    return Ok(ProgramCapacityLease {
                        counter: self.clone(),
                        count: requested,
                    });
                }
                Err(actual) => live = actual,
            }
        }
    }
}

impl ProgramCapacityLease {
    /// 原票据同时证明Renderer计数域，不允许同Device的另一Renderer借此绕过限额。
    pub(in crate::canvas_wgpu) fn belongs_to(&self, counter: &ProgramCounter) -> bool {
        Arc::ptr_eq(&self.counter.0, &counter.0)
    }

    /// 从原联合准入票据转移额度；不重复reserve，也不改变总live计数。
    pub(in crate::canvas_wgpu) fn split(&mut self, count: u32) -> Self {
        self.count = self
            .count
            .checked_sub(count)
            .expect("候选票据须覆盖实际PSO句柄");
        Self {
            counter: self.counter.clone(),
            count,
        }
    }
    pub(in crate::canvas_wgpu) fn count(&self) -> u32 {
        self.count
    }
}
impl Drop for ProgramCapacityLease {
    fn drop(&mut self) {
        let previous = self.counter.0.fetch_sub(self.count, Ordering::AcqRel);
        assert!(previous >= self.count, "作者程序数量票据不得重复退款");
    }
}

/// 每个元素是该次实际创建的PSO句柄，不以需求标记或源字符串代替GPU程序。
pub(in crate::canvas_wgpu) struct AuthorProgramOwner {
    _program: Arc<CompiledMaterialProgram>,
    _pipelines: Vec<wgpu::RenderPipeline>,
    _capacity: ProgramCapacityLease,
}
impl AuthorProgramOwner {
    pub(in crate::canvas_wgpu) fn new(
        program: Arc<CompiledMaterialProgram>,
        pipelines: Vec<wgpu::RenderPipeline>,
        capacity: ProgramCapacityLease,
    ) -> Arc<Self> {
        assert_eq!(pipelines.len() as u32, capacity.count());
        Arc::new(Self {
            _program: program,
            _pipelines: pipelines,
            _capacity: capacity,
        })
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn program(&self) -> &Arc<CompiledMaterialProgram> {
        &self._program
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        self._pipelines.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splitting_existing_ticket_transfers_capacity_without_early_refund() {
        let counter = ProgramCounter::default();
        let mut joint = counter.reserve(0, 12, 12).unwrap();
        let first = joint.split(4);
        let second = joint.split(8);
        assert_eq!(counter.live(), 12);
        assert_eq!(joint.count(), 0);
        drop(joint);
        assert_eq!(counter.live(), 12);
        drop(first);
        assert_eq!(counter.live(), 8);
        assert!(counter.reserve(0, 5, 12).is_err());
        drop(second);
        assert_eq!(counter.live(), 0);
    }
    #[test]
    fn capacity_identity_is_original_counter_scope_not_same_numeric_count() {
        let first = ProgramCounter::default();
        let second = ProgramCounter::default();
        let lease = first.reserve(0, 1, 1).unwrap();
        assert!(lease.belongs_to(&first));
        assert!(lease.belongs_to(&first.clone()));
        assert!(!lease.belongs_to(&second));
        assert_eq!(second.live(), 0);
        drop(lease);
        assert_eq!(first.live(), 0);
    }
}
