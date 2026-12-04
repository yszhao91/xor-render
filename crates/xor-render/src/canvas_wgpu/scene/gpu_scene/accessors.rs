//! GPU 对象和材质表的只读资源视图与统计。
use super::{BoundsTable, GpuSceneTables};

impl GpuSceneTables {
    /// draw引用当前已提交的唯一参数行；不能借已释放的冷mesh索引建立光程度量。
    pub(in crate::canvas_wgpu::scene) fn material_parameters_for_draw(
        &self,
        draw: u32,
    ) -> Option<super::super::materials::MaterialParameters> {
        let reference = self.references.values.get(draw as usize)?;
        self.materials
            .values
            .get(reference.material_slot as usize)
            .copied()
    }

    /// 持久对象域与物理来源域的真实行数，供获准LOD布局O(1)预检。
    pub(in crate::canvas_wgpu::scene) fn lod_input_rows(&self) -> [u64; 3] {
        [
            self.metadata.values.len() as u64,
            self.references.values.len() as u64,
            self.bounds.as_ref().map_or(0, BoundsTable::rows),
        ]
    }

    pub(in crate::canvas_wgpu::scene) fn reset_identity_scope(&mut self) {
        self.reset_scope = true;
    }

    pub(in crate::canvas_wgpu::scene) fn scope_reset_pending(&self) -> bool {
        self.reset_scope
    }

    pub(in crate::canvas_wgpu::scene) fn buffers(&self) -> [&wgpu::Buffer; 4] {
        [
            &self.transforms.buffer,
            &self.appearances.buffer,
            &self.references.buffer,
            &self.metadata.buffer,
        ]
    }

    pub(in crate::canvas_wgpu::scene) fn gpu_capacity_bytes(&self) -> u64 {
        self.transforms.capacity
            + self.appearances.capacity
            + self.references.capacity
            + self.metadata.capacity
    }

    pub(in crate::canvas_wgpu::scene) fn gpu_used_bytes(&self) -> u64 {
        (self.transforms.values.len() * 112
            + self.appearances.values.len() * 16
            + self.references.values.len() * 16
            + self.metadata.values.len() * std::mem::size_of::<super::ObjectMeta>()) as u64
    }

    pub(in crate::canvas_wgpu::scene) fn cpu_table_capacity_bytes(&self) -> u64 {
        (self
            .bounds
            .as_ref()
            .map_or(0, BoundsTable::cpu_capacity_bytes)
            + self.transforms.values.capacity() * 112
            + self.appearances.values.capacity() * 16
            + self.references.values.capacity() * 16
            + self.metadata.values.capacity() * std::mem::size_of::<super::ObjectMeta>()
            + self.materials.values.capacity()
                * (crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE as usize)
            + self.material_slots.counts.capacity() * 4) as u64
    }

    pub(in crate::canvas_wgpu::scene) fn material_buffer(&self) -> &wgpu::Buffer {
        &self.materials.buffer
    }

    pub(in crate::canvas_wgpu::scene) fn material_capacity_bytes(&self) -> u64 {
        self.materials.capacity
    }

    pub(in crate::canvas_wgpu::scene) fn material_used_bytes(&self) -> u64 {
        self.materials.values.len() as u64
            * crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE
    }

    pub(in crate::canvas_wgpu::scene) fn active_material_parameters(&self) -> u32 {
        self.material_slots.active_count()
    }
}
