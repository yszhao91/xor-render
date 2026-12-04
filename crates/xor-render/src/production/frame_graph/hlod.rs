//! 真实原目录prefix Copy与camera cut Storage读取，Flat/LOD账本明确分域。
mod access;
pub(in crate::production::frame_graph) use access::extend as extend_existing;
mod api;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HlodGraphBuffer {
    pub source_allocation_id: u64,
    pub source_bytes: u64,
    pub frame_allocation_id: u64,
    pub frame_bytes: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HlodGraphLayout {
    groups: u32,
    buffers: [Option<HlodGraphBuffer>; 2],
}
impl HlodGraphLayout {
    /// 同序[原Visibility账本,原MeshLOD账本]；跨域相同数字ID不表示别名。
    pub fn new(
        groups: u32,
        buffers: [Option<HlodGraphBuffer>; 2],
    ) -> Result<Self, super::ProductionGraphError> {
        if !(1..=4096).contains(&groups)
            || buffers.iter().all(Option::is_none)
            || buffers.iter().flatten().any(|b| {
                b.source_allocation_id == 0
                    || b.frame_allocation_id == 0
                    || b.source_allocation_id == b.frame_allocation_id
                    || b.source_bytes == 0
                    || b.source_bytes % 32 != 0
                    || b.frame_bytes / 32 > u64::from(u32::MAX)
                    || b.source_bytes.checked_add(u64::from(groups) * 32) != Some(b.frame_bytes)
            })
        {
            return Err(super::ProductionGraphError::InvalidGraph(
                "HLOD必须完整同版prefix和有界forest cut".into(),
            ));
        }
        Ok(Self { groups, buffers })
    }
    pub fn enabled(&self) -> bool {
        self.groups != 0
    }
    pub fn groups(&self) -> u32 {
        self.groups
    }
    pub fn buffers(&self) -> &[Option<HlodGraphBuffer>; 2] {
        &self.buffers
    }
}
