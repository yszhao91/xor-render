//! 原GPU可见性Pass内的actual Copy→Storage范围，不改变Scene/Instance ABI。
mod access;
mod api;
/// 同原visibility账本的真实分配描述，不是全域裸ID。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpatialCoarseGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpatialCoarseGraphLayout {
    source: Option<SpatialCoarseGraphBuffer>,
    frame: Option<SpatialCoarseGraphBuffer>,
    roots: u32,
}
impl SpatialCoarseGraphLayout {
    /// source两段Copy跳过header.word6；frame尾含16份独立root任务行。
    pub fn new(
        source: SpatialCoarseGraphBuffer,
        frame: SpatialCoarseGraphBuffer,
        roots: u32,
    ) -> Result<Self, super::ProductionGraphError> {
        let expected = source
            .logical_bytes
            .checked_add((u64::from(roots) + 1) * 16 * 4);
        if roots == 0
            || source.allocation_id == 0
            || frame.allocation_id == 0
            || source.allocation_id == frame.allocation_id
            || source.logical_bytes < 32
            || frame.logical_bytes / 4 > u64::from(u32::MAX)
            || !source.logical_bytes.is_multiple_of(4)
            || expected != Some(frame.logical_bytes)
        {
            return Err(super::ProductionGraphError::InvalidGraph(
                "HISM root copy必须为同域两独立actual owner和完整16行".into(),
            ));
        }
        Ok(Self {
            source: Some(source),
            frame: Some(frame),
            roots,
        })
    }
    pub fn enabled(&self) -> bool {
        self.frame.is_some()
    }
    pub fn source(&self) -> Option<SpatialCoarseGraphBuffer> {
        self.source
    }
    pub fn frame(&self) -> Option<SpatialCoarseGraphBuffer> {
        self.frame
    }
    pub fn roots(&self) -> u32 {
        self.roots
    }
    /// 每次实际Copy的offset/bytes，不包含CPU独立初始化的word6及root任务尾。
    pub fn copy_ranges(&self) -> Option<[[u64; 2]; 2]> {
        self.source.map(|s| [[0, 24], [28, s.logical_bytes - 28]])
    }
}

/// HLOD最后扩展保留原同帧root Copy/Traverse声明。
pub(in crate::production::frame_graph) fn extend_for_hlod(
    g: crate::RenderGraph,
    m: Vec<(crate::PassId, super::ProductionPass)>,
    layout: &SpatialCoarseGraphLayout,
) -> Result<
    (
        crate::RenderGraph,
        Vec<(crate::PassId, super::ProductionPass)>,
    ),
    super::ProductionGraphError,
> {
    access::extend(g, m, layout)
}
pub(in crate::production::frame_graph) use access::extend as extend_for_reflection_probes;
