//! 对象、材质与边界Buffer逻辑descriptor容量；不是驱动物理分配或VRAM驻留。
use serde::{Deserialize, Serialize};

/// GPU Scene四表、参数、可选bounds，及Attributes路径的属性和fallback材质Uniform。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneTableBufferMemory {
    /// 成功生产帧已记录；旧JSON缺字段默认false不表示测得零容量。
    pub recorded: bool,
    pub current_capacity_bytes: u64,
    /// 当前、缓存、旧Copy/Compute/Raster读者及未消费计划的全部逻辑费用。
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    pub budget_bytes: u64,
    pub transform_capacity_bytes: u64,
    pub appearance_capacity_bytes: u64,
    pub reference_capacity_bytes: u64,
    pub metadata_capacity_bytes: u64,
    pub material_parameters_capacity_bytes: u64,
    /// 唯一typed named bank实际descriptor容量；不混入采样Uniform。
    pub named_parameter_capacity_bytes: u64,
    pub bounds_capacity_bytes: u64,
    pub attribute_capacity_bytes: u64,
    pub material_uniform_capacity_bytes: u64,
    /// 所有当前唯一48B材质采样Uniform，属于同一个原场景表预算域。
    pub material_sampling_capacity_bytes: u64,
}
