//! GPU绑定组系统
//!
//! 管理shader资源绑定（uniform buffer、texture、sampler）

use std::collections::HashMap;

/// 绑定组布局条目类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindingType {
    /// Uniform Buffer
    UniformBuffer,
    /// Storage Buffer
    StorageBuffer,
    /// Texture (2D)
    Texture2D,
    /// Texture (Cube)
    TextureCube,
    /// Sampler
    Sampler,
}

/// 绑定组布局条目
#[derive(Debug, Clone)]
pub struct BindGroupLayoutEntry {
    /// 绑定索引
    pub binding: u32,
    /// 绑定类型
    pub binding_type: BindingType,
    /// 可见性（vertex/fragment/compute）
    pub visibility: ShaderStage,
}

/// Shader阶段标志
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShaderStage {
    bits: u32,
}

impl ShaderStage {
    pub const VERTEX: Self = Self { bits: 1 };
    pub const FRAGMENT: Self = Self { bits: 2 };
    pub const COMPUTE: Self = Self { bits: 4 };
    pub const ALL: Self = Self { bits: 7 };

    /// 创建空的shader阶段
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    /// 组合多个阶段
    pub fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }

    /// 检查是否包含指定阶段
    pub fn contains(self, other: Self) -> bool {
        (self.bits & other.bits) == other.bits
    }
}

/// 绑定组布局
#[derive(Debug, Clone)]
pub struct BindGroupLayout {
    /// 布局名称
    name: String,
    /// 布局条目
    entries: Vec<BindGroupLayoutEntry>,
}

impl BindGroupLayout {
    /// 创建新的绑定组布局
    pub fn new(name: String) -> Self {
        Self {
            name,
            entries: Vec::new(),
        }
    }

    /// 添加绑定条目
    pub fn add_entry(&mut self, entry: BindGroupLayoutEntry) {
        self.entries.push(entry);
    }

    /// 获取布局名称
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 获取所有条目
    pub fn entries(&self) -> &[BindGroupLayoutEntry] {
        &self.entries
    }

    /// 查找指定绑定索引的条目
    pub fn find_entry(&self, binding: u32) -> Option<&BindGroupLayoutEntry> {
        self.entries.iter().find(|e| e.binding == binding)
    }
}

/// 绑定资源
#[derive(Debug, Clone)]
pub enum BindingResource {
    /// Buffer资源（offset, size）
    Buffer { offset: u64, size: u64 },
    /// Texture资源
    Texture,
    /// Sampler资源
    Sampler,
}

/// 绑定组条目
#[derive(Debug, Clone)]
pub struct BindGroupEntry {
    /// 绑定索引
    pub binding: u32,
    /// 绑定资源
    pub resource: BindingResource,
}

/// 绑定组
#[derive(Debug)]
pub struct BindGroup {
    /// 绑定组布局
    layout: BindGroupLayout,
    /// 绑定条目
    entries: Vec<BindGroupEntry>,
}

impl BindGroup {
    /// 创建新的绑定组
    pub fn new(layout: BindGroupLayout) -> Self {
        Self {
            layout,
            entries: Vec::new(),
        }
    }

    /// 添加绑定条目
    pub fn add_entry(&mut self, entry: BindGroupEntry) {
        self.entries.push(entry);
    }

    /// 获取布局
    pub fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    /// 获取所有条目
    pub fn entries(&self) -> &[BindGroupEntry] {
        &self.entries
    }

    /// 查找指定绑定索引的条目
    pub fn find_entry(&self, binding: u32) -> Option<&BindGroupEntry> {
        self.entries.iter().find(|e| e.binding == binding)
    }
}

/// 绑定组管理器
pub struct BindGroupManager {
    /// 布局缓存
    layouts: HashMap<String, BindGroupLayout>,
    /// 绑定组缓存
    bind_groups: HashMap<String, BindGroup>,
}

impl BindGroupManager {
    /// 创建新的绑定组管理器
    pub fn new() -> Self {
        Self {
            layouts: HashMap::new(),
            bind_groups: HashMap::new(),
        }
    }

    /// 注册布局
    pub fn register_layout(&mut self, layout: BindGroupLayout) {
        let name = layout.name().to_string();
        self.layouts.insert(name, layout);
    }

    /// 获取布局
    pub fn get_layout(&self, name: &str) -> Option<&BindGroupLayout> {
        self.layouts.get(name)
    }

    /// 创建绑定组
    pub fn create_bind_group(&mut self, name: String, layout_name: &str) -> Option<&mut BindGroup> {
        let layout = self.layouts.get(layout_name)?.clone();
        let bind_group = BindGroup::new(layout);
        self.bind_groups.insert(name.clone(), bind_group);
        self.bind_groups.get_mut(&name)
    }

    /// 获取绑定组
    pub fn get_bind_group(&self, name: &str) -> Option<&BindGroup> {
        self.bind_groups.get(name)
    }

    /// 获取绑定组（可变）
    pub fn get_bind_group_mut(&mut self, name: &str) -> Option<&mut BindGroup> {
        self.bind_groups.get_mut(name)
    }

    /// 移除绑定组
    pub fn remove_bind_group(&mut self, name: &str) -> bool {
        self.bind_groups.remove(name).is_some()
    }

    /// 清空所有绑定组
    pub fn clear(&mut self) {
        self.bind_groups.clear();
    }

    /// 获取绑定组数量
    pub fn bind_group_count(&self) -> usize {
        self.bind_groups.len()
    }

    /// 获取布局数量
    pub fn layout_count(&self) -> usize {
        self.layouts.len()
    }
}

impl Default for BindGroupManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
