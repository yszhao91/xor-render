//! 所有活版本及尚未消费的预留共用一个原子收费计数器。
use super::{lease::ResourceLease, reservation::ResourceReservation};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum ResourceBudgetError {
    Capacity {
        required_bytes: u64,
        limit_bytes: u64,
    },
    ArithmeticOverflow,
    ReservationExceeded {
        requested_bytes: u64,
        remaining_bytes: u64,
    },
}

#[derive(Debug)]
enum Capacity {
    Fixed(u64),
    // 各读者共享同一个容量水位。该数字仅供准入与回收调度，不转为物理分配尺寸。
    Elastic(AtomicU64),
}

#[derive(Debug)]
pub(super) struct Account {
    capacity: Capacity,
    pub charged: AtomicU64,
    next_id: AtomicU64,
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct ResourceBudget {
    pub(super) account: Arc<Account>,
}

impl ResourceBudget {
    /// 不可失败构造器的多个实际种子分别持有凭证；别名不应把其他种子永久绑住。
    /// 配置额度小于种子时仍记录实际收费，首次reserve（含0B）拒绝而不提高额度。
    pub(in crate::canvas_wgpu) fn with_initial_parts<const N: usize>(
        limit: u64,
        bytes: [u64; N],
    ) -> (Self, [ResourceLease; N]) {
        let initial = bytes
            .iter()
            .try_fold(0_u64, |sum, bytes| sum.checked_add(*bytes))
            .expect("固定初始资源容量不能溢出");
        let next_id = u64::try_from(N)
            .ok()
            .and_then(|count| count.checked_add(1))
            .expect("固定初始资源数量不能耗尽身份");
        let budget = Self {
            account: Arc::new(Account {
                capacity: Capacity::Fixed(limit),
                charged: AtomicU64::new(initial),
                next_id: AtomicU64::new(next_id),
            }),
        };
        let leases = std::array::from_fn(|index| {
            ResourceLease::new(budget.account.clone(), index as u64 + 1, bytes[index])
        });
        (budget, leases)
    }

    /// 种子资源始终显式收费；低于种子的配置仍会在首次计划时被拒绝。
    /// 仅用于既有不可失败构造器，不可用此入口绕过后续资源准入。
    pub(in crate::canvas_wgpu) fn with_initial(
        limit: u64,
        initial_bytes: u64,
    ) -> (Self, ResourceLease) {
        let (budget, [lease]) = Self::with_initial_parts(limit, [initial_bytes]);
        (budget, lease)
    }

    /// 空账本按实际活跃请求增长。显式配额仍通过 with_initial 构造。
    pub(in crate::canvas_wgpu) fn elastic() -> Self {
        Self {
            account: Arc::new(Account {
                capacity: Capacity::Elastic(AtomicU64::new(0)),
                charged: AtomicU64::new(0),
                next_id: AtomicU64::new(0),
            }),
        }
    }

    /// 整批新增分配只做一次准入；拒绝不会分配GPU资源或改变计数器。
    pub(in crate::canvas_wgpu) fn reserve(
        &self,
        bytes: u64,
    ) -> Result<ResourceReservation, ResourceBudgetError> {
        self.try_reserve(bytes, true)
    }

    /// 带缓存的调用方先尝试已有容量，给空闲资源一次实际退役机会。
    pub(in crate::canvas_wgpu) fn reserve_existing(
        &self,
        bytes: u64,
    ) -> Result<ResourceReservation, ResourceBudgetError> {
        self.try_reserve(bytes, false)
    }

    fn try_reserve(
        &self,
        bytes: u64,
        allow_growth: bool,
    ) -> Result<ResourceReservation, ResourceBudgetError> {
        let mut current = self.account.charged.load(Ordering::Acquire);
        loop {
            let required = current
                .checked_add(bytes)
                .ok_or(ResourceBudgetError::ArithmeticOverflow)?;
            let limit_bytes = self.limit_bytes();
            if required > limit_bytes {
                match &self.account.capacity {
                    Capacity::Elastic(high) if allow_growth => {
                        // 只提高逻辑水位。其它线程可能同时归还或申请，收费仍须通过下方 CAS。
                        high.fetch_max(required, Ordering::AcqRel);
                    }
                    _ => {
                        return Err(ResourceBudgetError::Capacity {
                            required_bytes: required,
                            limit_bytes,
                        });
                    }
                }
            }
            match self.account.charged.compare_exchange_weak(
                current,
                required,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Ok(ResourceReservation::new(self.account.clone(), bytes)),
                Err(actual) => current = actual,
            }
        }
    }

    /// 当前活凭证和未消费预留之和；不是驱动或物理显存统计。
    pub(in crate::canvas_wgpu) fn used_bytes(&self) -> u64 {
        self.account.charged.load(Ordering::Acquire)
    }

    pub(in crate::canvas_wgpu) fn limit_bytes(&self) -> u64 {
        match &self.account.capacity {
            Capacity::Fixed(limit) => *limit,
            Capacity::Elastic(high) => high.load(Ordering::Acquire),
        }
    }
}

impl Account {
    pub(super) fn next_id(&self) -> Result<u64, ResourceBudgetError> {
        self.next_id
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| ResourceBudgetError::ArithmeticOverflow)
    }

    pub(super) fn release(&self, bytes: u64) {
        let previous = self.charged.fetch_sub(bytes, Ordering::AcqRel);
        debug_assert!(previous >= bytes, "资源凭证不能重复退款");
    }
}
