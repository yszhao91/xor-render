//! 对象表保持原32B前缀，独立追加16B稳定覆盖seed；属性实例ABI仍144B。

use super::super::mesh::SceneInstance;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(super) struct ObjectTransform {
    pub(super) model: [[f32; 4]; 4],
    pub(super) normal: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(super) struct ObjectAppearance {
    pub(super) tint: [f32; 4],
}

/// 临时 GPU 身份；第四分量是当前绘制的参数表索引，不是资产或业务材质 ID。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
pub(super) struct ObjectRef {
    pub(super) slot: u32,
    pub(super) generation: u32,
    pub(super) scope: u32,
    pub(super) material_slot: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
pub(super) struct ObjectMeta {
    pub(super) generation: u32,
    pub(super) alive: u32,
    pub(super) scope: u32,
    /// bit0悬停、bit1选择；生命周期generation/alive/scope仍独立校验。
    pub(super) reserved: u32,
    /// x可见层、y光照所属层、z主隐藏/投影政策、w保留零；原身份偏移保持。
    pub(super) layer_data: [u32; 4],
    /// 来自业务对象ID，独立于临时GPU slot/generation/scope；末两分量保留零。
    pub(super) coverage_seed: [u32; 4],
}

impl From<SceneInstance> for ObjectTransform {
    fn from(instance: SceneInstance) -> Self {
        Self {
            model: instance.model,
            normal: {
                let mut normal = instance.normal;
                // 交互标志独立进入32B元数据，悬停/换层不上传112B变换。
                normal[1][3] = 0.0;
                normal
            },
        }
    }
}

impl From<SceneInstance> for ObjectAppearance {
    fn from(instance: SceneInstance) -> Self {
        Self {
            tint: instance.tint,
        }
    }
}
