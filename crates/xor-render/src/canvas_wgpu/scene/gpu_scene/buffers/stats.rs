//! 表上传的实际字节/命令/重分配统计，保持原数值合同。
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct TableUpload {
    pub(in crate::canvas_wgpu::scene) bounds_bytes: u64,
    pub(in crate::canvas_wgpu::scene) bounds_calls: u32,
    pub(in crate::canvas_wgpu::scene) bytes: u64,
    pub(in crate::canvas_wgpu::scene) calls: u32,
    pub(in crate::canvas_wgpu::scene) reallocations: u32,
    pub(in crate::canvas_wgpu::scene) records: u32,
    pub(in crate::canvas_wgpu::scene) material_bytes: u64,
    pub(in crate::canvas_wgpu::scene) material_calls: u32,
    pub(in crate::canvas_wgpu::scene) material_copy_commands: u32,
    pub(in crate::canvas_wgpu::scene) material_copy_bytes: u64,
}

impl std::ops::AddAssign for TableUpload {
    fn add_assign(&mut self, other: Self) {
        self.bytes += other.bytes;
        self.calls += other.calls;
        self.reallocations += other.reallocations;
        self.records += other.records;
        self.material_bytes += other.material_bytes;
        self.material_calls += other.material_calls;
        self.material_copy_commands += other.material_copy_commands;
        self.material_copy_bytes += other.material_copy_bytes;
    }
}
