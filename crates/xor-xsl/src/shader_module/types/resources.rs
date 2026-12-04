//! 资源声明权限和形状；只读反射不推导物理句柄、生命周期或设备支持。
use super::ShaderScalarKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderModuleResource {
    pub name: Option<String>,
    pub group: u32,
    pub binding: u32,
    pub kind: ShaderModuleResourceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderBufferAddressSpace {
    Uniform,
    Storage { read: bool, write: bool },
}

/// 最小binding字节数来自Core规范化后的真实Naga布局；None不能按0字节建立GPU绑定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderBufferLayout {
    pub minimum_size: Option<u64>,
    pub runtime_array_stride: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderTextureDimension {
    D1,
    D2,
    D3,
    Cube,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShaderTextureClass {
    Sampled {
        kind: ShaderScalarKind,
        multisampled: bool,
    },
    Depth {
        multisampled: bool,
    },
    External,
    /// 格式名锁定Naga29的枚举拼写；Host须按原格式Owner映射，不据名称猜设备资格。
    Storage {
        naga29_format: String,
        read: bool,
        write: bool,
        atomic: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderBindingArraySize {
    Constant(u32),
    Runtime,
    /// 关联同一反射overrides目录；特化后再核实际descriptor数量。
    Override {
        override_index: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShaderModuleResourceKind {
    Buffer {
        address_space: ShaderBufferAddressSpace,
        layout: ShaderBufferLayout,
    },
    Texture {
        dimension: ShaderTextureDimension,
        arrayed: bool,
        class: ShaderTextureClass,
    },
    Sampler {
        comparison: bool,
    },
    BindingArray {
        element: Box<Self>,
        size: ShaderBindingArraySize,
    },
    AccelerationStructure {
        vertex_return: bool,
    },
}
