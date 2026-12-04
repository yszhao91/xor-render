//! 从当前实际Buffer与独立凭证交叉核对容量；旧owner通过同一账本保留费用。
use super::GpuVisibility;
use crate::production::VisibilityBufferMemory;

impl GpuVisibility {
    pub(in crate::canvas_wgpu::scene) fn memory(&self) -> VisibilityBufferMemory {
        let mut memory = VisibilityBufferMemory {
            recorded: true,
            params_capacity_bytes: self.params.size(),
            live_capacity_bytes: self.budget.used_bytes(),
            budget_bytes: self.budget.limit_bytes(),
            ..Default::default()
        };
        debug_assert_eq!(memory.params_capacity_bytes, self.params_lease.bytes());
        if let Some(scene) = &self.scene {
            let sizes = [
                scene.scratch.size(),
                scene.scan_stages.size(),
                scene.catalog.size(),
                scene.visible.size(),
                scene.args.size(),
                scene.leases.bases.bytes(),
            ];
            let leases = &scene.leases;
            debug_assert_eq!(
                sizes,
                [
                    leases.scratch.bytes(),
                    leases.scan_stages.bytes(),
                    leases.catalog.bytes(),
                    leases.visible.bytes(),
                    leases.args.bytes(),
                    leases.bases.bytes(),
                ]
            );
            [
                memory.scratch_capacity_bytes,
                memory.scan_stages_capacity_bytes,
                memory.catalog_capacity_bytes,
                memory.visible_capacity_bytes,
                memory.indirect_capacity_bytes,
                memory.bases_capacity_bytes,
            ] = sizes;
            if let Some(tree) = &scene.hierarchy {
                memory.hierarchy_capacity_bytes = tree.buffer().size();
                debug_assert_eq!(memory.hierarchy_capacity_bytes, tree.lease.bytes());
            }
            if let Some(count) = scene.draw_count() {
                memory.draw_count = count.memory();
            }
        }
        memory.current_capacity_bytes = [
            memory.params_capacity_bytes,
            memory.scratch_capacity_bytes,
            memory.scan_stages_capacity_bytes,
            memory.catalog_capacity_bytes,
            memory.visible_capacity_bytes,
            memory.indirect_capacity_bytes,
            memory.bases_capacity_bytes,
            memory.hierarchy_capacity_bytes,
            memory.draw_count.current_capacity_bytes,
        ]
        .into_iter()
        .sum();
        memory.current_capacity_bytes += self.maintenance_bytes();
        memory.retained_capacity_bytes = memory
            .live_capacity_bytes
            .saturating_sub(memory.current_capacity_bytes);
        memory
    }
}

impl super::super::SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn visibility_memory(&self) -> VisibilityBufferMemory {
        let mut memory = self
            .visibility
            .as_ref()
            .map_or_else(VisibilityBufferMemory::default, GpuVisibility::memory);
        let caster_bytes = self
            .shadow_casters
            .as_ref()
            .map_or(0, |c| c.memory().current_capacity_bytes);
        memory.recorded = true;
        memory.current_capacity_bytes += caster_bytes;
        memory.shadow_caster_capacity_bytes = caster_bytes;
        memory.shadow_caster_family_count = self
            .shadow_casters
            .as_ref()
            .map_or(0, |c| c.graph_layout().family_count);
        // 即使LOD替代camera目录，原账号也一直存在；不得把两域live相加两次。
        memory.live_capacity_bytes = self.visibility_budget.used_bytes();
        memory.budget_bytes = self.visibility_budget.limit_bytes();
        memory.retained_capacity_bytes = memory
            .live_capacity_bytes
            .saturating_sub(memory.current_capacity_bytes);
        memory
    }
}
