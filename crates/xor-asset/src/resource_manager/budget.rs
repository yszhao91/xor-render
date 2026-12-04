//! 原所有者的budget职责；复用同一模型和执行合同。
use super::*;

/// 内存预算管理
#[derive(Debug)]
pub struct MemoryBudget {
    pub(super) total: usize,
    pub(super) used: AtomicUsize,
    pub(super) reserved: AtomicUsize,
}

impl MemoryBudget {
    pub fn new(total: usize) -> Self {
        Self {
            total,
            used: AtomicUsize::new(0),
            reserved: AtomicUsize::new(0),
        }
    }

    pub fn allocate(&self, size: usize) -> XorResult<()> {
        let current_used = self.used.load(Ordering::SeqCst);
        let current_reserved = self.reserved.load(Ordering::SeqCst);

        if current_used + current_reserved + size > self.total {
            return Err(XorError::message(format!(
                "内存预算不足：需要{}字节，可用{}字节",
                size,
                self.available()
            )));
        }

        self.used.fetch_add(size, Ordering::SeqCst);
        Ok(())
    }

    pub fn free(&self, size: usize) {
        self.used.fetch_sub(size, Ordering::SeqCst);
    }

    pub fn reserve(&self, size: usize) -> XorResult<()> {
        let current_used = self.used.load(Ordering::SeqCst);
        let current_reserved = self.reserved.load(Ordering::SeqCst);

        if current_used + current_reserved + size > self.total {
            return Err(XorError::message(format!(
                "内存预算不足：需要{}字节，可用{}字节",
                size,
                self.available()
            )));
        }

        self.reserved.fetch_add(size, Ordering::SeqCst);
        Ok(())
    }

    pub fn unreserve(&self, size: usize) {
        self.reserved.fetch_sub(size, Ordering::SeqCst);
    }

    pub fn available(&self) -> usize {
        let used = self.used.load(Ordering::SeqCst);
        let reserved = self.reserved.load(Ordering::SeqCst);
        self.total.saturating_sub(used + reserved)
    }

    pub fn used(&self) -> usize {
        self.used.load(Ordering::SeqCst)
    }

    pub fn total(&self) -> usize {
        self.total
    }
}

/// 资源统计
#[derive(Debug, Clone, Default)]
pub struct ResourceStats {
    pub total_resources: usize,
    pub total_memory: usize,
    pub preload_count: usize,
    pub resident_count: usize,
    pub on_demand_count: usize,
    pub critical_count: usize,
    pub high_count: usize,
    pub normal_count: usize,
    pub low_count: usize,
}

impl ResourceStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_resource(
        &mut self,
        lifetime: ResourceLifetime,
        priority: ResourcePriority,
        size: usize,
    ) {
        self.total_resources += 1;
        self.total_memory += size;

        match lifetime {
            ResourceLifetime::Preload => self.preload_count += 1,
            ResourceLifetime::Resident => self.resident_count += 1,
            ResourceLifetime::OnDemand => self.on_demand_count += 1,
        }

        match priority {
            ResourcePriority::Critical => self.critical_count += 1,
            ResourcePriority::High => self.high_count += 1,
            ResourcePriority::Normal => self.normal_count += 1,
            ResourcePriority::Low => self.low_count += 1,
        }
    }

    pub fn remove_resource(
        &mut self,
        lifetime: ResourceLifetime,
        priority: ResourcePriority,
        size: usize,
    ) {
        self.total_resources = self.total_resources.saturating_sub(1);
        self.total_memory = self.total_memory.saturating_sub(size);

        match lifetime {
            ResourceLifetime::Preload => self.preload_count = self.preload_count.saturating_sub(1),
            ResourceLifetime::Resident => {
                self.resident_count = self.resident_count.saturating_sub(1)
            }
            ResourceLifetime::OnDemand => {
                self.on_demand_count = self.on_demand_count.saturating_sub(1)
            }
        }

        match priority {
            ResourcePriority::Critical => {
                self.critical_count = self.critical_count.saturating_sub(1)
            }
            ResourcePriority::High => self.high_count = self.high_count.saturating_sub(1),
            ResourcePriority::Normal => self.normal_count = self.normal_count.saturating_sub(1),
            ResourcePriority::Low => self.low_count = self.low_count.saturating_sub(1),
        }
    }
}
