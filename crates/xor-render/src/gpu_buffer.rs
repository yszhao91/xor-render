//! GPU Buffer管理系统
//!
//! 管理顶点缓冲、索引缓冲、Uniform缓冲等GPU缓冲资源

use std::collections::HashMap;

/// Buffer使用标志
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferUsage {
    bits: u32,
}

impl BufferUsage {
    pub const VERTEX: Self = Self { bits: 1 };
    pub const INDEX: Self = Self { bits: 2 };
    pub const UNIFORM: Self = Self { bits: 4 };
    pub const STORAGE: Self = Self { bits: 8 };
    pub const COPY_SRC: Self = Self { bits: 16 };
    pub const COPY_DST: Self = Self { bits: 32 };

    /// 创建空的使用标志
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    /// 组合多个使用标志
    pub fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }

    /// 检查是否包含指定标志
    pub fn contains(self, other: Self) -> bool {
        (self.bits & other.bits) == other.bits
    }
}

/// Buffer描述符
#[derive(Debug, Clone)]
pub struct BufferDescriptor {
    /// Buffer名称
    pub label: String,
    /// Buffer大小（字节）
    pub size: u64,
    /// 使用标志
    pub usage: BufferUsage,
    /// 是否映射到CPU可读
    pub mapped_at_creation: bool,
}

impl BufferDescriptor {
    /// 创建新的Buffer描述符
    pub fn new(label: String, size: u64, usage: BufferUsage) -> Self {
        Self {
            label,
            size,
            usage,
            mapped_at_creation: false,
        }
    }

    /// 设置映射标志
    pub fn with_mapped(mut self, mapped: bool) -> Self {
        self.mapped_at_creation = mapped;
        self
    }
}

/// Buffer句柄
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferHandle(u64);

impl BufferHandle {
    /// 创建新的Buffer句柄
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// 获取句柄ID
    pub fn id(&self) -> u64 {
        self.0
    }

    /// 创建无效句柄
    pub fn invalid() -> Self {
        Self(u64::MAX)
    }

    /// 检查句柄是否有效
    pub fn is_valid(&self) -> bool {
        self.0 != u64::MAX
    }
}

/// Buffer信息
#[derive(Debug, Clone)]
struct BufferInfo {
    /// Buffer描述符
    descriptor: BufferDescriptor,
    /// 引用计数
    ref_count: usize,
}

/// GPU Buffer管理器
pub struct GpuBufferManager {
    /// Buffer信息映射
    buffers: HashMap<BufferHandle, BufferInfo>,
    /// 下一个Buffer ID
    next_id: u64,
    /// 总分配大小
    total_allocated: u64,
}

impl GpuBufferManager {
    /// 创建新的Buffer管理器
    pub fn new() -> Self {
        Self {
            buffers: HashMap::new(),
            next_id: 0,
            total_allocated: 0,
        }
    }

    /// 创建Buffer
    pub fn create_buffer(&mut self, descriptor: BufferDescriptor) -> BufferHandle {
        let handle = BufferHandle::new(self.next_id);
        self.next_id += 1;

        let size = descriptor.size;
        let info = BufferInfo {
            descriptor,
            ref_count: 1,
        };

        self.buffers.insert(handle, info);
        self.total_allocated += size;

        handle
    }

    /// 销毁Buffer
    pub fn destroy_buffer(&mut self, handle: BufferHandle) -> bool {
        if let Some(info) = self.buffers.remove(&handle) {
            self.total_allocated -= info.descriptor.size;
            true
        } else {
            false
        }
    }

    /// 获取Buffer信息
    pub fn get_buffer_info(&self, handle: BufferHandle) -> Option<&BufferDescriptor> {
        self.buffers.get(&handle).map(|info| &info.descriptor)
    }

    /// 增加引用计数
    pub fn add_ref(&mut self, handle: BufferHandle) -> bool {
        if let Some(info) = self.buffers.get_mut(&handle) {
            info.ref_count += 1;
            true
        } else {
            false
        }
    }

    /// 减少引用计数
    pub fn release(&mut self, handle: BufferHandle) -> bool {
        if let Some(info) = self.buffers.get_mut(&handle) {
            info.ref_count = info.ref_count.saturating_sub(1);
            if info.ref_count == 0 {
                self.destroy_buffer(handle);
            }
            true
        } else {
            false
        }
    }

    /// 获取引用计数
    pub fn ref_count(&self, handle: BufferHandle) -> usize {
        self.buffers
            .get(&handle)
            .map(|info| info.ref_count)
            .unwrap_or(0)
    }

    /// 获取Buffer数量
    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    /// 获取总分配大小
    pub fn total_allocated(&self) -> u64 {
        self.total_allocated
    }

    /// 清空所有Buffer
    pub fn clear(&mut self) {
        self.buffers.clear();
        self.total_allocated = 0;
    }

    /// 检查Buffer是否存在
    pub fn contains(&self, handle: BufferHandle) -> bool {
        self.buffers.contains_key(&handle)
    }

    /// 获取所有Buffer句柄
    pub fn all_handles(&self) -> Vec<BufferHandle> {
        self.buffers.keys().copied().collect()
    }
}

impl Default for GpuBufferManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
