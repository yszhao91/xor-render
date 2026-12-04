//! CPU 空间拓扑/refit 的事实计数；不冒充 GPU 节点访问或可见数。
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialFrameDiagnostics {
    pub tree_rebuilt: bool,
    /// 分批构建/初始化的实际本帧工作项，不是性能收益。
    #[serde(default)]
    pub maintenance_work_items: u32,
    #[serde(default)]
    pub maintenance_pending: bool,
    #[serde(default)]
    pub maintenance_published: bool,
    #[serde(default)]
    pub maintenance_budget_deferred: bool,
    #[serde(default)]
    pub maintenance_cpu_capacity_bytes: u64,
    #[serde(default)]
    pub coarse_roots_tested: u64,
    #[serde(default)]
    pub coarse_roots_rejected: u64,
    #[serde(default)]
    pub coarse_frame_copy_bytes: u64,
    /// Morton 排序、拓扑及派生 CSR 的冷 CPU 时间，不含 GPU 缓冲初始化。
    pub build_cpu_ns: u64,
    pub refit_cpu_ns: u64,
    pub upload_cpu_ns: u64,
    pub cpu_refit_nodes_visited: u64,
    pub cpu_refit_leaf_references_tested: u64,
    /// 高密度refit临时来源目录与变化值Vec容量；不含稀疏HashMap和其他计划容器。
    #[serde(default)]
    pub cpu_refit_dense_lookup_capacity_bytes: u64,
    /// 实际编码的节点 Delta 字节；冷初始化单独见容量。
    pub uploaded_node_bytes: u64,
}
