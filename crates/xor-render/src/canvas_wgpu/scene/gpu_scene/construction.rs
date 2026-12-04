//! 初始Storage分配分别收费；恢复只使用已有账本与计划先准入的种子。
use super::*;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        bounds: bool,
        limit: u64,
    ) -> Self {
        let sizes = super::super::instance_buffers::budget::seed_parts(true, bounds);
        let (budget, leases) =
            ResourceBudget::with_initial_parts(limit, sizes.map(|n| n.unwrap_or(0)));
        let mut leases = leases.map(Some);
        if !bounds {
            leases[5] = None;
        }
        Self::with_identities(device, budget, leases, ObjectSlots::default())
    }

    pub(super) fn new_recovery(
        device: &wgpu::Device,
        budget: ResourceBudget,
        leases: [Option<ResourceLease>; 6],
        scope: u32,
    ) -> Self {
        assert_ne!(scope, 0, "恢复构造前必须准入身份域");
        Self::with_identities(device, budget, leases, ObjectSlots::empty_with_scope(scope))
    }

    fn with_identities(
        device: &wgpu::Device,
        budget: ResourceBudget,
        leases: [Option<ResourceLease>; 6],
        identities: ObjectSlots,
    ) -> Self {
        let [
            transform,
            appearance,
            references,
            metadata,
            materials,
            bounds,
        ] = leases;
        Self {
            bounds: bounds.map(|lease| BoundsTable::new(device, lease)),
            transforms: StorageTable::new(device, "Xor GPU Scene transforms", transform.unwrap()),
            appearances: StorageTable::new(
                device,
                "Xor GPU Scene appearances",
                appearance.unwrap(),
            ),
            references: StorageTable::new(
                device,
                "Xor GPU Scene draw object references",
                references.unwrap(),
            ),
            metadata: StorageTable::new(
                device,
                "Xor GPU Scene object generations",
                metadata.unwrap(),
            ),
            materials: StorageTable::new(
                device,
                "Xor GPU Scene material parameters",
                materials.unwrap(),
            ),
            material_slots: MaterialSlots::default(),
            identities,
            reset_scope: false,
            budget,
        }
    }
}
