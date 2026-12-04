//! 地形三个真实Buffer的同版范围；算法在既有GpuMeshLod内部执行。
mod access;
mod api;
use super::ProductionGraphError;
/// 原MeshLOD账本中已经获准的真实allocation；不创建第二额度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
}
/// directory64B/patch，双scratch各4B*patch*16；NoRender Disabled。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerrainGraphLayout {
    buffers: Option<[TerrainGraphBuffer; 3]>,
    maximum_level: u32,
    active_view_mask: u32,
}
impl TerrainGraphLayout {
    pub fn new(
        buffers: [TerrainGraphBuffer; 3],
        maximum_level: u32,
        active_view_mask: u32,
    ) -> Result<Self, ProductionGraphError> {
        if !(3..=5).contains(&maximum_level)
            || active_view_mask == 0
            || active_view_mask >> 16 != 0
            || buffers
                .iter()
                .any(|b| b.allocation_id == 0 || b.logical_bytes == 0)
            || !buffers[0].logical_bytes.is_multiple_of(64)
            || buffers
                .iter()
                .any(|b| b.logical_bytes != buffers[0].logical_bytes)
            || (0..3)
                .any(|i| (i + 1..3).any(|j| buffers[i].allocation_id == buffers[j].allocation_id))
        {
            return Err(ProductionGraphError::InvalidGraph(
                "地形patch/scratch实际目录不匹配".into(),
            ));
        }
        Ok(Self {
            buffers: Some(buffers),
            maximum_level,
            active_view_mask,
        })
    }
    pub fn enabled(&self) -> bool {
        self.buffers.is_some()
    }
    pub fn buffers(&self) -> Option<&[TerrainGraphBuffer; 3]> {
        self.buffers.as_ref()
    }
    pub fn maximum_level(&self) -> u32 {
        self.maximum_level
    }
    pub fn active_view_mask(&self) -> u32 {
        self.active_view_mask
    }
}
pub(in crate::production::frame_graph) use access::extend;
