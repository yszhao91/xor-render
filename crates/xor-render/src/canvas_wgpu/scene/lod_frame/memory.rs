//! 从实际descriptor与原分配票据交叉核对；保留版本由同一个账本统计。
use super::super::SceneRenderer;
use crate::production::MeshLodBufferMemory;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn mesh_lod_memory(&self) -> MeshLodBufferMemory {
        let mut memory = MeshLodBufferMemory {
            recorded: true,
            live_capacity_bytes: self.lod_budget.used_bytes(),
            budget_bytes: self.lod_budget.limit_bytes(),
            ..Default::default()
        };
        if let Some(lod) = &self.lod {
            let sizes = lod.actual_buffer_sizes();
            [
                memory.sources_capacity_bytes,
                memory.errors_capacity_bytes,
                memory.catalog_capacity_bytes,
                memory.selected_capacity_bytes,
                memory.visible_capacity_bytes,
                memory.indirect_capacity_bytes,
                memory.bases_capacity_bytes,
                memory.params_capacity_bytes,
                memory.selectors_capacity_bytes,
                memory.scratch_capacity_bytes,
                memory.history_capacity_bytes,
            ] = sizes;
            memory.current_capacity_bytes = sizes.into_iter().sum();
            memory.terrain_capacity_bytes = lod
                .terrain
                .as_ref()
                .map_or(0, |terrain| terrain.actual_capacity_bytes());
            memory.current_capacity_bytes += memory.terrain_capacity_bytes;
            debug_assert_eq!(memory.current_capacity_bytes, lod.capacity_bytes);
            if let Some(count) = lod.draw_count() {
                memory.draw_count = count.memory();
                memory.current_capacity_bytes += memory.draw_count.current_capacity_bytes;
            }
        }
        memory.retained_capacity_bytes = memory
            .live_capacity_bytes
            .saturating_sub(memory.current_capacity_bytes);
        memory
    }
}
