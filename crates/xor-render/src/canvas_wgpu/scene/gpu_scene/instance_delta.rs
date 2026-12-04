//! 对象字段的纯局部计划与一次消费；隐藏来源不依赖绘制引用。
mod commit;
mod metadata;
mod plan;
#[cfg(test)]
mod tests;

use super::{ObjectAppearance, ObjectKey, ObjectMeta, ObjectTransform};
use crate::canvas_wgpu::resource_budget::ResourceLease;

/// 来自持久来源的规范owner；不能用任意绘制槽代替隐藏对象身份。
pub(in crate::canvas_wgpu::scene) struct ObjectMetaWrite {
    pub(in crate::canvas_wgpu::scene) owner: ObjectKey,
    pub(in crate::canvas_wgpu::scene) interaction_flags: u32,
    pub(in crate::canvas_wgpu::scene) layers: u32,
    pub(in crate::canvas_wgpu::scene) lighting_layers: u32,
    pub(in crate::canvas_wgpu::scene) shadow_flags: u32,
}

pub(in crate::canvas_wgpu::scene) struct ObjectTableDeltaPlan {
    transforms: Vec<(usize, ObjectTransform)>,
    appearances: Vec<(usize, ObjectAppearance)>,
    metadata: Vec<(usize, ObjectMeta)>,
    records: u32,
    staging_bytes: u64,
    scatter_bytes: u64,
    scope: u32,
    leases: [ResourceLease; 3],
}

impl ObjectTableDeltaPlan {
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> u64 {
        self.staging_bytes
    }
    pub(in crate::canvas_wgpu::scene) fn scatter_bytes(&self) -> u64 {
        self.scatter_bytes
    }
}
