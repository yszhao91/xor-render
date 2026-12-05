//! 本次完整纯计划的已接受或待接受资产视图；不能混用 desired 与旧 resolved。
use crate::production::{RenderMeshAsset, ResolvedMeshLodChain};
use std::collections::HashMap;

pub(in crate::canvas_wgpu::scene) type ResolvedMeshLods = HashMap<String, ResolvedMeshLodChain>;

pub(in crate::canvas_wgpu::scene) struct SceneMeshAssetView<'a> {
    pub(in crate::canvas_wgpu::scene) meshes: &'a HashMap<String, RenderMeshAsset>,
    pub(in crate::canvas_wgpu::scene) terrains:
        &'a HashMap<String, crate::production::RenderTerrainGridAsset>,
    pub(in crate::canvas_wgpu::scene) controls:
        &'a HashMap<String, crate::production::RenderTerrainControlAsset>,
    pub(in crate::canvas_wgpu::scene) lods: &'a ResolvedMeshLods,
    pub(in crate::canvas_wgpu::scene) max_buffer_size: u64,
    /// 目标页容量仍夹到实际Device单Buffer上限。
    pub(in crate::canvas_wgpu::scene) geometry_page_bytes: u64,
    /// CPU完整逻辑几何预检额度；不将Device单页上限当全场上限。
    pub(in crate::canvas_wgpu::scene) geometry_prepare_limit_bytes: u64,
    pub(in crate::canvas_wgpu::scene) lod_enabled: bool,
    /// Worker同旧Scene联合额度中的候选上限；旧同步路径保持原各域合同。
    pub(in crate::canvas_wgpu::scene) joint_cpu_limit: Option<u64>,
    /// 同原宿主任务的取消标志；同步CLI和Detached明确None。
    pub(in crate::canvas_wgpu::scene) cancel: Option<&'a std::sync::atomic::AtomicBool>,
}
