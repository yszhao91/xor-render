//! GPU实例化缓冲管理系统
//!
//! 提供高效的实例数据管理和批量上传功能

use std::collections::HashMap;

/// 实例缓冲管理器
///
/// 管理多个实例缓冲，支持动态分配和批量上传
pub struct InstanceBufferManager {
    /// 缓冲映射
    buffers: HashMap<InstanceBufferHandle, InstanceBufferInfo>,
    /// 下一个缓冲ID
    next_id: u64,
    /// 总实例数
    total_instances: usize,
    /// 总内存使用（字节）
    total_memory: usize,
}

impl InstanceBufferManager {
    /// 创建新的实例缓冲管理器
    pub fn new() -> Self {
        Self {
            buffers: HashMap::new(),
            next_id: 0,
            total_instances: 0,
            total_memory: 0,
        }
    }

    /// 创建实例缓冲
    ///
    /// # 参数
    /// * `capacity` - 缓冲容量（最大实例数）
    ///
    /// # 返回
    /// 缓冲句柄
    pub fn create_buffer(&mut self, capacity: usize) -> InstanceBufferHandle {
        let handle = InstanceBufferHandle::new(self.next_id);
        self.next_id += 1;

        let info = InstanceBufferInfo::new(capacity);
        self.total_memory += info.memory_usage();
        self.buffers.insert(handle, info);

        handle
    }

    /// 销毁实例缓冲
    pub fn destroy_buffer(&mut self, handle: InstanceBufferHandle) -> bool {
        if let Some(info) = self.buffers.remove(&handle) {
            self.total_instances -= info.count();
            self.total_memory -= info.memory_usage();
            true
        } else {
            false
        }
    }

    /// 添加实例数据
    pub fn add_instance(
        &mut self,
        handle: InstanceBufferHandle,
        instance: InstanceData,
    ) -> Result<(), String> {
        if let Some(info) = self.buffers.get_mut(&handle) {
            let old_count = info.count();
            info.add(instance)?;
            self.total_instances += info.count() - old_count;
            Ok(())
        } else {
            Err("无效的缓冲句柄".to_string())
        }
    }

    /// 批量添加实例数据
    pub fn add_instances(
        &mut self,
        handle: InstanceBufferHandle,
        instances: &[InstanceData],
    ) -> Result<(), String> {
        if let Some(info) = self.buffers.get_mut(&handle) {
            let old_count = info.count();

            if info.instances.len() + instances.len() > info.capacity {
                return Err("实例缓冲容量不足".to_string());
            }

            info.instances.extend_from_slice(instances);
            info.dirty = true;
            self.total_instances += info.count() - old_count;
            Ok(())
        } else {
            Err("无效的缓冲句柄".to_string())
        }
    }

    /// 清空实例缓冲
    pub fn clear_buffer(&mut self, handle: InstanceBufferHandle) -> bool {
        if let Some(info) = self.buffers.get_mut(&handle) {
            self.total_instances -= info.count();
            info.clear();
            true
        } else {
            false
        }
    }

    /// 获取实例数量
    pub fn instance_count(&self, handle: InstanceBufferHandle) -> usize {
        self.buffers
            .get(&handle)
            .map(|info| info.count())
            .unwrap_or(0)
    }

    /// 获取缓冲容量
    pub fn buffer_capacity(&self, handle: InstanceBufferHandle) -> usize {
        self.buffers
            .get(&handle)
            .map(|info| info.capacity)
            .unwrap_or(0)
    }

    /// 检查缓冲是否已满
    pub fn is_buffer_full(&self, handle: InstanceBufferHandle) -> bool {
        self.buffers
            .get(&handle)
            .map(|info| info.is_full())
            .unwrap_or(false)
    }

    /// 获取实例数据（用于上传到GPU）
    pub fn get_instances(&self, handle: InstanceBufferHandle) -> Option<&[InstanceData]> {
        self.buffers
            .get(&handle)
            .map(|info| info.instances.as_slice())
    }

    /// 检查缓冲是否需要更新
    pub fn is_dirty(&self, handle: InstanceBufferHandle) -> bool {
        self.buffers
            .get(&handle)
            .map(|info| info.dirty)
            .unwrap_or(false)
    }

    /// 标记缓冲为已更新
    pub fn mark_clean(&mut self, handle: InstanceBufferHandle) {
        if let Some(info) = self.buffers.get_mut(&handle) {
            info.dirty = false;
        }
    }

    /// 获取总实例数
    pub fn total_instance_count(&self) -> usize {
        self.total_instances
    }

    /// 获取缓冲数量
    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    /// 获取总内存使用（字节）
    pub fn total_memory_usage(&self) -> usize {
        self.total_memory
    }

    /// 获取缓冲内存使用（字节）
    pub fn buffer_memory_usage(&self, handle: InstanceBufferHandle) -> usize {
        self.buffers
            .get(&handle)
            .map(|info| info.memory_usage())
            .unwrap_or(0)
    }

    /// 清空所有缓冲
    pub fn clear_all(&mut self) {
        for info in self.buffers.values_mut() {
            info.clear();
        }
        self.total_instances = 0;
    }

    /// 重置管理器（销毁所有缓冲）
    pub fn reset(&mut self) {
        self.buffers.clear();
        self.total_instances = 0;
        self.total_memory = 0;
    }

    /// 检查句柄是否有效
    pub fn contains(&self, handle: InstanceBufferHandle) -> bool {
        self.buffers.contains_key(&handle)
    }

    /// 获取所有缓冲句柄
    pub fn all_handles(&self) -> Vec<InstanceBufferHandle> {
        self.buffers.keys().copied().collect()
    }
}

impl Default for InstanceBufferManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

#[path = "instance_buffer/instance.rs"]
mod instance;
pub use instance::InstanceBufferHandle;
use instance::InstanceBufferInfo;
pub use instance::InstanceData;
