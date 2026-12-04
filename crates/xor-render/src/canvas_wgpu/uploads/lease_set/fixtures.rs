//! 实际预算账户生成真实 Arc 凭证；oracle 用输入序号，不使用候选哈希键。

use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};

pub(super) struct Fixture {
    pub budgets: Vec<ResourceBudget>,
    pub leases: Vec<ResourceLease>,
}

impl Fixture {
    pub fn new(count: usize, domains: usize) -> Self {
        let budgets: Vec<_> = (0..domains.max(1))
            .map(|_| {
                let (budget, seed) = ResourceBudget::with_initial(u64::MAX, 0);
                drop(seed);
                budget
            })
            .collect();
        let leases = (0..count)
            .map(|index| {
                let bytes = (index % 7 + 1) as u64;
                budgets[index % budgets.len()]
                    .reserve(bytes)
                    .unwrap()
                    .lease(bytes)
                    .unwrap()
            })
            .collect();
        Self { budgets, leases }
    }

    pub fn used_bytes(&self) -> u64 {
        self.budgets.iter().map(ResourceBudget::used_bytes).sum()
    }

    pub fn verify(&self, actual: &[ResourceLease], expected: &[usize]) {
        assert_eq!(actual.len(), expected.len());
        for (lease, &source) in actual.iter().zip(expected) {
            assert!(lease.same_allocation(&self.leases[source]));
        }
    }
}
