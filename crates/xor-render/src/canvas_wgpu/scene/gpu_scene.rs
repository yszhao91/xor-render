//! GPU Scene 对象表的生产存储、身份与增量上传。业务身份仍属于宿主。

mod abi;
mod accessors;
mod budget;
mod buffers;
mod commit;
mod construction;
#[cfg(feature = "gpu-diagnostics")]
mod diagnostics;
mod identity;
mod instance_delta;
mod material_commit;
mod material_delta;
mod material_slots;
mod memory;
mod object_bounds;
mod planning;
mod recovery;
mod resource_leases;
use object_bounds::{BoundsPlan, BoundsTable};
#[cfg(test)]
mod test_access;
#[cfg(test)]
mod tests;

use super::materials::MaterialParameters;
use abi::{ObjectAppearance, ObjectMeta, ObjectRef, ObjectTransform};
pub(super) use budget::BudgetedGpuScenePlan;
pub(super) use buffers::TableUpload;
use buffers::{StorageTable, TablePlan};
pub(in crate::canvas_wgpu::scene) use identity::ObjectKey;
use identity::ObjectSlots;
pub(in crate::canvas_wgpu::scene) use instance_delta::{ObjectMetaWrite, ObjectTableDeltaPlan};
pub(super) use material_delta::BudgetedMaterialDeltaPlan as MaterialDeltaPlan;
use material_slots::MaterialSlots;

/// 所有准入与管线最低绑定尺寸共享真实Rust ABI，不再各自复制字节常量。
pub(super) const TABLE_STRIDES: [u64; 4] = [
    std::mem::size_of::<ObjectTransform>() as u64,
    std::mem::size_of::<ObjectAppearance>() as u64,
    std::mem::size_of::<ObjectRef>() as u64,
    std::mem::size_of::<ObjectMeta>() as u64,
];

pub(super) struct GpuSceneTables {
    bounds: Option<BoundsTable>,
    transforms: StorageTable<ObjectTransform>,
    appearances: StorageTable<ObjectAppearance>,
    references: StorageTable<ObjectRef>,
    metadata: StorageTable<ObjectMeta>,
    materials: StorageTable<MaterialParameters>,
    material_slots: MaterialSlots,
    identities: ObjectSlots,
    reset_scope: bool,
    pub(in crate::canvas_wgpu::scene) budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
}

pub(super) struct GpuScenePlan {
    bounds: Option<BoundsPlan>,
    transforms: TablePlan<ObjectTransform>,
    appearances: TablePlan<ObjectAppearance>,
    references: TablePlan<ObjectRef>,
    metadata: TablePlan<ObjectMeta>,
    materials: TablePlan<MaterialParameters>,
    material_slots: MaterialSlots,
    identities: ObjectSlots,
}
