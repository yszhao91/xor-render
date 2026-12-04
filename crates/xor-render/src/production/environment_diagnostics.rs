//! HDR照明环境的实际工作与逻辑版本容量；不推导驱动显存或画质等级。

/// 固定Cook实现身份；源码/程序冻结之外，报告也显式区分数值算法。
pub const ENVIRONMENT_COOK_ALGORITHM_ID: &str =
    "XOR_CUBE_HDR16F_ADAPTIVE_AREA16_CROSSFACE4_SOURCE32_LAMBERT6144_GGX256_DFG512_V2";
/// 当前固定Cook算法的修订；旧报告缺字段时保持None，不推断历史实现。
pub const ENVIRONMENT_COOK_ALGORITHM_REVISION: u32 = 2;

/// 仅环境预算域的已准入逻辑容量；所有命令/日志的最后票据释放才退款。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnvironmentMemory {
    pub current_capacity_bytes: u64,
    pub live_capacity_bytes: u64,
    pub retained_capacity_bytes: u64,
    pub budget_bytes: u64,
    pub current_scratch_capacity_bytes: u64,
    pub fallback_capacity_bytes: u64,
}

/// 本次编码的环境事实；空视口和旧报告 recorded=false，不沿用上次Cook事件。
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnvironmentDiagnostics {
    pub recorded: bool,
    /// 分帧策略才记录进度；旧报告和Immediate路径保持None。
    pub update: Option<super::EnvironmentUpdateDiagnostics>,
    /// 当前HDR派生版本的算法修订；不是本帧发生Cook的标志。
    pub cook_algorithm_revision: Option<u32>,
    /// 当前HDR版本每个漫反射输出合作的调用数；不是物理工作组大小或本帧Cook次数。
    pub cook_diffuse_lanes_per_output: Option<u32>,
    pub supported_sampling: bool,
    pub supported_cook: bool,
    pub actual_mode: crate::canvas_scene::EnvironmentMode,
    pub cook_required: bool,
    pub dfg_cook_required: bool,
    pub ready: bool,
    pub source_size: [u32; 2],
    pub source_cube_size: u32,
    pub recipe_count: u32,
    pub evaluation_count: u64,
    /// 当前派生版本在尚未收到真实提交完成前的实际重复编码次数。
    pub repeated_cooks: u64,
    pub source_uploaded_bytes: u64,
    pub params_uploaded_bytes: u64,
    pub scalar_updates: u64,
    pub source_updates: u64,
    /// 本帧真实创建的合并group2数量；由生产绑定叶记录。
    pub bindings_created: u32,
    pub memory: EnvironmentMemory,
    /// 实际Probe请求/当前完整版本/当帧工作；不是场景捕获能力。
    pub reflection_probes: ReflectionProbeDiagnostics,
    /// 声明Sheen的实际logical draw存在；E尚未Ready时Direct保原GGX底层。
    pub sheen_requested: bool,
    pub sheen_energy_ready: bool,
    pub sheen_environment_ready: bool,
    pub sheen_waiting_for_energy: bool,
    /// 本次编码真实Charlie/E分派，不沿用NoRender前的历史工作。
    pub sheen_recipe_count: u32,
    pub sheen_evaluation_count: u64,
    /// 本切片未分配GPU计数器；不将数学预期0冒称GPU观测。
    pub zero_weight_gpu_measured: bool,
    pub zero_weight_fallbacks: Option<u64>,
    /// half源量化的独立CPU统计，不属于GPU画质测量。
    pub maximum_absolute_quantization_error: f64,
    pub maximum_relative_quantization_error: f64,
}

/// 最多两作者Probe的有限事实；Sheen只使用global Charlie。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ReflectionProbeDiagnostics {
    pub requested: u32,
    pub ready: u32,
    pub pending: u32,
    pub retained_old_source: u32,
    pub recipe_count: u32,
    pub evaluation_count: u64,
    pub source_copy_bytes: u64,
    pub params_copy_bytes: u64,
    pub waiting_for_budget: bool,
    pub sheen_global_only: bool,
}
