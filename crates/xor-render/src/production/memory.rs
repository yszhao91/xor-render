//! 已创建场景缓冲的容量与有效字节，不冒充驱动总显存或进程总内存。

use serde::{Deserialize, Serialize};

/// 跟踪当前常驻缓冲；不包含驱动对齐、纹理、暂存、旧提交在途分配。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneBufferMemory {
    /// CPU实例缓存Vec/槽数组/共享ID文本；不含HashMap、Arc头及内部材质/名称载荷。
    #[serde(default)]
    pub cpu_instance_cache_capacity_bytes: u64,
    pub vertex_capacity_bytes: u64,
    pub index_capacity_bytes: u64,
    pub instance_capacity_bytes: u64,
    pub vertex_used_bytes: u64,
    pub index_used_bytes: u64,
    pub instance_used_bytes: u64,
    /// 可见性启用时的对象世界 AABB 表，独立于实例表和扫描暂存资源。
    #[serde(default)]
    pub bounds_capacity_bytes: u64,
    #[serde(default)]
    pub bounds_used_bytes: u64,
    /// Storage 参数表或属性降级逐组 Uniform 的实际创建字节；不含驱动对齐。
    #[serde(default)]
    pub material_parameter_capacity_bytes: u64,
    #[serde(default)]
    pub material_parameter_used_bytes: u64,
    /// 当前唯一实际材质采样Uniform；与数值参数表分开，不能漏计。
    #[serde(default)]
    pub material_sampling_capacity_bytes: u64,
    /// 原场景表预算中的唯一named参数银行实际容量。
    pub named_parameter_capacity_bytes: u64,
    /// CPU 几何/实例/参数数值和索引 Vec 容量；不包含快照/HashMap/批次/资产。
    pub cpu_geometry_capacity_bytes: u64,
    /// 世界边界归并节点、叶记录与其 ID 的已分配 CPU 容量。
    #[serde(default)]
    pub cpu_bounds_capacity_bytes: u64,
    /// GPU Scene 表及参数槽分配器的 CPU 数值 Vec 容量；不包括 HashMap/空闲列表。
    #[serde(default)]
    pub cpu_gpu_scene_table_capacity_bytes: u64,
    /// 当前空间节点/排列 GPU 缓冲容量；也是 visibility_capacity_bytes 的一部分。
    #[serde(default)]
    pub spatial_capacity_bytes: u64,
    /// 空间拓扑、排列、来源映射和 CSR Vec 的实际已分配容量。
    #[serde(default)]
    pub cpu_spatial_capacity_bytes: u64,
}
