//! 生产帧的实际编码工作量和异步 GPU 样本合同。

use serde::{Deserialize, Serialize};

use super::ProductionPass;

mod work;
pub use work::RenderWorkStats;

/// 本帧单个生产阶段的 CPU 命令编码耗时和实际工作量。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuPassTiming {
    pub pass: ProductionPass,
    pub encode_time_ns: u64,
    pub work: RenderWorkStats,
}

/// 已完成查询的单个 GPU 阶段，包含阶段内的 GPU 空隙，不是 Shader 指令计时。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuPassTiming {
    pub pass: ProductionPass,
    pub duration_ms: f64,
}

/// 实际 GPU 细阶段；包括可见性与环境 Cook，不代表 Shader 指令计时。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuKernelPhase {
    /// GPU 原引用 flag 清零，不是 Compute 分派。
    ClearSpatialFlags,
    TraverseHierarchy,
    ScanFlags,
    CullScan,
    ScanLevels,
    ScatterVisible,
    WriteArguments,
    EnvironmentConvert,
    EnvironmentMips,
    EnvironmentProjection,
    EnvironmentDiffuse,
    EnvironmentPrefilter,
    EnvironmentDfg,
    OcclusionSeedSelection,
    OcclusionDepth,
    OcclusionPyramid,
    // 仅尾部追加，保留既有诊断/serde编号。
    MeshLodSelect,
    MeshLodCountScan,
    MeshLodScanLevels,
    MeshLodScatterVisible,
    MeshLodWriteArguments,
    /// 独立于实例剔除的物理绘制命令压缩，尾部追加保留旧身份。
    DrawCountClassify,
    DrawCountScanLevels,
    DrawCountScatter,
    /// 单工作组一次完成剔除、前缀、有序散射和间接命令写入。
    CullScatterArguments,
}

#[cfg(feature = "wgpu-backend")]
impl GpuKernelPhase {
    /// 细阶段必须落在自己的生产父阶段内，不能借用别的 Pass 的时间戳范围。
    pub(crate) fn parent_pass(self) -> ProductionPass {
        match self {
            Self::DrawCountClassify | Self::DrawCountScanLevels | Self::DrawCountScatter => {
                ProductionPass::GpuDrawCount
            }
            Self::MeshLodSelect
            | Self::MeshLodCountScan
            | Self::MeshLodScanLevels
            | Self::MeshLodScatterVisible
            | Self::MeshLodWriteArguments => ProductionPass::GpuMeshLod,
            Self::OcclusionSeedSelection => ProductionPass::SeedSelection,
            Self::OcclusionDepth => ProductionPass::OccluderDepth,
            Self::OcclusionPyramid => ProductionPass::HzbBuild,
            Self::EnvironmentConvert
            | Self::EnvironmentMips
            | Self::EnvironmentProjection
            | Self::EnvironmentDiffuse
            | Self::EnvironmentPrefilter
            | Self::EnvironmentDfg => ProductionPass::EnvironmentCook,
            Self::ClearSpatialFlags
            | Self::TraverseHierarchy
            | Self::ScanFlags
            | Self::CullScatterArguments
            | Self::CullScan
            | Self::ScanLevels
            | Self::ScatterVisible
            | Self::WriteArguments => ProductionPass::GpuVisibility,
        }
    }
}

#[cfg(test)]
#[path = "timing/lod_tests.rs"]
mod lod_tests;

/// 阶段两端实际时间戳，含依赖/空隙；不是硬件 Shader 指令计时。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuKernelTiming {
    pub phase: GpuKernelPhase,
    /// 可见性使用实际视图编号；环境 Cook 阶段固定为 0。
    pub view_index: u32,
    /// 可见性使用实际扫描层级；环境 Cook 阶段固定为 0。
    pub scan_level: u32,
    pub duration_ms: f64,
}

/// 延迟返回的真实GPU样本；render流的frame_index是绘制编号，upload流是上传跨度编号。
/// 两域不可互比；上传关联见upload_work，空视图跨度不能拼到下一绘制帧。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuFrameTiming {
    pub frame_index: u64,
    /// 单批环境Cook的版本和绝对recipe范围；帧号沿本结构关联。
    #[serde(default)]
    pub environment_batch: Option<super::EnvironmentBatchTiming>,
    /// 此样本若来自独立上传查询，描述渲染Pass前聚合Copy/Scatter；不是纯ENV计时。
    #[serde(default)]
    pub upload_work: Option<super::GpuUploadWork>,
    #[serde(default)]
    pub timestamp_span: Option<super::GpuTimestampSpan>,
    pub total_ms: f64,
    pub passes: Vec<GpuPassTiming>,
    #[serde(default)]
    pub kernels: Vec<GpuKernelTiming>,
}

/// 累计查询覆盖率。槽位耗尽时跳过测量，不阻塞或重用在途回读缓冲。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuTimingCoverage {
    pub attempted_frames: u64,
    pub scheduled_frames: u64,
    pub slot_exhausted_frames: u64,
    pub map_failed_frames: u64,
    pub invalid_results: u64,
    /// 编码器/命令缓冲被丢弃的查询；没有 GPU 样本，独立于映射失败与槽位耗尽。
    #[serde(default)]
    pub cancelled_frames: u64,
    /// 有界查询容量耗尽的 Compute 阶段；阶段仍实际执行，不发布伪时间。
    #[serde(default)]
    pub omitted_kernels: u64,
}
