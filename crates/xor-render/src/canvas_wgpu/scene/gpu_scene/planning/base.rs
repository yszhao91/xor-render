//! 完整计划的 CPU 基线：当前表借用现存行，恢复基线没有 GPU 句柄或持久行。
use super::super::{
    GpuSceneTables, MaterialParameters, MaterialSlots, ObjectAppearance, ObjectMeta, ObjectRef,
    ObjectSlots, ObjectTransform, buffers::TableBase, object_bounds::BoundsBase,
};

pub(super) struct PlanningBase<'a> {
    pub(super) bounds: Option<BoundsBase<'a>>,
    pub(super) transforms: TableBase<'a, ObjectTransform>,
    pub(super) appearances: TableBase<'a, ObjectAppearance>,
    pub(super) references: TableBase<'a, ObjectRef>,
    pub(super) metadata: TableBase<'a, ObjectMeta>,
    pub(super) materials: TableBase<'a, MaterialParameters>,
    pub(super) material_slots: MaterialSlots,
    pub(super) identities: ObjectSlots,
}

impl<'a> PlanningBase<'a> {
    /// 普通来源重置也先纯 CPU 空身份计划；取号推迟至联合准入最后一步。
    pub(super) fn current_identities(identities: &ObjectSlots, reset: bool) -> ObjectSlots {
        if reset {
            ObjectSlots::empty_unbound()
        } else {
            identities.clone()
        }
    }

    pub(super) fn current(tables: &'a GpuSceneTables) -> Self {
        Self {
            bounds: tables.bounds.as_ref().map(|table| table.base()),
            transforms: tables.transforms.base(),
            appearances: tables.appearances.base(),
            references: tables.references.base(),
            metadata: tables.metadata.base(),
            materials: tables.materials.base(),
            material_slots: tables.material_slots.clone(),
            identities: Self::current_identities(&tables.identities, tables.reset_scope),
        }
    }

    pub(super) fn initial(visibility: bool) -> Self {
        Self {
            bounds: visibility.then(BoundsBase::initial),
            transforms: TableBase::initial("Xor GPU Scene transforms"),
            appearances: TableBase::initial("Xor GPU Scene appearances"),
            references: TableBase::initial("Xor GPU Scene draw object references"),
            metadata: TableBase::initial("Xor GPU Scene object generations"),
            materials: TableBase::initial("Xor GPU Scene material parameters"),
            material_slots: MaterialSlots::default(),
            identities: ObjectSlots::empty_unbound(),
        }
    }
}
