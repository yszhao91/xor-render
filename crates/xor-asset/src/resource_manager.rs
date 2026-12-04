use parking_lot::RwLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use xor_base::{XorError, XorResult};

/// 资源生命周期
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceLifetime {
    Preload,  // 预加载，启动时加载
    Resident, // 常驻，永不卸载
    OnDemand, // 按需加载，可自动卸载
}

/// 资源优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResourcePriority {
    Critical = 3, // 关键资源，最高优先级
    High = 2,     // 高优先级
    Normal = 1,   // 普通优先级
    Low = 0,      // 低优先级
}

/// 引用计数trait
pub trait RefCounted {
    fn add_ref(&self);
    fn release(&self) -> usize;
    fn ref_count(&self) -> usize;
}

/// 资源句柄
pub struct ResourceHandle<T> {
    inner: Arc<ResourceInner<T>>,
}

struct ResourceInner<T> {
    data: T,
    ref_count: AtomicUsize,
    size: usize,
    lifetime: ResourceLifetime,
    priority: ResourcePriority,
}

impl<T> ResourceHandle<T> {
    pub fn new(
        data: T,
        size: usize,
        lifetime: ResourceLifetime,
        priority: ResourcePriority,
    ) -> Self {
        Self {
            inner: Arc::new(ResourceInner {
                data,
                ref_count: AtomicUsize::new(1),
                size,
                lifetime,
                priority,
            }),
        }
    }

    pub fn get(&self) -> &T {
        &self.inner.data
    }

    pub fn size(&self) -> usize {
        self.inner.size
    }

    pub fn lifetime(&self) -> ResourceLifetime {
        self.inner.lifetime
    }

    pub fn priority(&self) -> ResourcePriority {
        self.inner.priority
    }
}

impl<T> RefCounted for ResourceHandle<T> {
    fn add_ref(&self) {
        self.inner.ref_count.fetch_add(1, Ordering::SeqCst);
    }

    fn release(&self) -> usize {
        let count = self.inner.ref_count.fetch_sub(1, Ordering::SeqCst);
        count.saturating_sub(1)
    }

    fn ref_count(&self) -> usize {
        self.inner.ref_count.load(Ordering::SeqCst)
    }
}

impl<T> Clone for ResourceHandle<T> {
    fn clone(&self) -> Self {
        self.add_ref();
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T> Drop for ResourceHandle<T> {
    fn drop(&mut self) {
        self.release();
    }
}

/// 资源管理器
pub struct ResourceManager<T> {
    resources: RwLock<Vec<ResourceHandle<T>>>,
    budget: MemoryBudget,
    stats: RwLock<ResourceStats>,
}

impl<T> ResourceManager<T> {
    pub fn new(memory_budget: usize) -> Self {
        Self {
            resources: RwLock::new(Vec::new()),
            budget: MemoryBudget::new(memory_budget),
            stats: RwLock::new(ResourceStats::new()),
        }
    }

    pub fn add_resource(
        &self,
        data: T,
        size: usize,
        lifetime: ResourceLifetime,
        priority: ResourcePriority,
    ) -> XorResult<ResourceHandle<T>> {
        self.budget.allocate(size)?;

        let handle = ResourceHandle::new(data, size, lifetime, priority);
        self.resources.write().push(handle.clone());

        let mut stats = self.stats.write();
        stats.add_resource(lifetime, priority, size);

        Ok(handle)
    }

    pub fn remove_resource(&self, handle: &ResourceHandle<T>) {
        let size = handle.size();
        let lifetime = handle.lifetime();
        let priority = handle.priority();

        self.budget.free(size);

        let mut stats = self.stats.write();
        stats.remove_resource(lifetime, priority, size);
    }

    pub fn stats(&self) -> ResourceStats {
        self.stats.read().clone()
    }

    pub fn available_memory(&self) -> usize {
        self.budget.available()
    }

    pub fn used_memory(&self) -> usize {
        self.budget.used()
    }
}

#[cfg(test)]
mod tests;

#[path = "resource_manager/budget.rs"]
mod budget;
pub use budget::MemoryBudget;
pub use budget::ResourceStats;
