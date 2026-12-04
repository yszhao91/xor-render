//! 实际描述/payload冷缓存合计；稳态O(1)，live读取既有全活account。
use super::types::GeometryPages;
use crate::production::GeometryBufferMemory;

impl GeometryPages {
    pub(in crate::canvas_wgpu::scene) fn memory(&self) -> GeometryBufferMemory {
        let [vertex_capacity_bytes, index_capacity_bytes] = self.capacity_sum;
        let current_capacity_bytes = vertex_capacity_bytes + index_capacity_bytes;
        let live_capacity_bytes = self.budget.used_bytes();
        GeometryBufferMemory {
            recorded: true,
            page_count: self.pages.len() as u32,
            vertex_used_bytes: self.used_sum[0],
            index_used_bytes: self.used_sum[1],
            current_capacity_bytes,
            live_capacity_bytes,
            retained_capacity_bytes: live_capacity_bytes.saturating_sub(current_capacity_bytes),
            budget_bytes: self.budget.limit_bytes(),
            vertex_capacity_bytes,
            index_capacity_bytes,
        }
    }
}
