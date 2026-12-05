//! 真实 CPU 准备阶段；计时包含宿主调用的驱动编码，不代表 GPU 执行。
use serde::{Deserialize, Serialize};

/// 几何装配的实际执行来源；历史recorded=false的默认值不代表曾执行同步准备。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneCpuPreparationOrigin {
    #[default]
    Inline,
    Worker,
}

/// 已接纳后台候选的真实CPU计时；CPU租约ID只在同profile额度域内关联候选，不代替来源proof。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneCpuWorkerReceipt {
    pub allocation_id: u64,
    pub total_cpu_ns: u64,
    /// 包含同候选分页成本，禁止与paging再次相加。
    pub geometry_cpu_ns: u64,
    pub geometry_paging_cpu_ns: u64,
}

/// 成功编码帧的准备时间，纳秒；scene_resources 是包含 Delta 子阶段的外层，禁止重复求和。
/// recorded=false 表示历史报告未采集，不能把缺失的零解释成零成本。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneCpuPreparationDiagnostics {
    pub recorded: bool,
    /// 非阻塞设备轮询、完成/取消退役、通道回收与帧数检查。
    pub upload_pool_begin_cpu_ns: u64,
    /// 初始 Uniform 暂存预留及已有 Copy/Scatter 重放编码。
    pub upload_initial_reserve_replay_cpu_ns: u64,
    pub asset_update_cpu_ns: u64,
    /// 完整/兼容/Delta 场景资源总时间，包含以下 Delta 与现有上传/refit 分项。
    pub scene_resources_cpu_ns: u64,
    /// 成功普通Full冷分页（scene_resources内项）；稳态/Delta为0，不与外层重复相加。
    pub geometry_paging_cpu_ns: u64,
    /// 本帧普通Full或恢复Full有完整分域；历史/稳态/Delta的零项不能解释为零成本。
    pub full_scene_domains_recorded: bool,
    pub scene_cpu_preparation_origin: SceneCpuPreparationOrigin,
    /// 只投影原已接纳候选receipt；不计入本次前台scene_resources整数账。
    pub scene_cpu_worker_receipt: Option<SceneCpuWorkerReceipt>,
    /// 后台total>=geometry>=paging关系错误明确可见，不能夹零伪称有效计时。
    pub scene_cpu_worker_domain_overrun_ns: u64,
    /// 冷几何/批次/作者IR资格及几何上传计划；已扣除独立分页时间。
    pub full_geometry_batch_plan_cpu_ns: u64,
    /// 原几何区间的可选细分；关闭/历史为None，Worker的build字段为None而非零。
    /// 仅overrun为零时四项（无builder按未执行处理）之和才等于上面的原计时。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_geometry_stages: Option<FullGeometryPreparationDiagnostics>,
    /// 原Bounds/skin/HLOD/visibility与实例资源计划，不是GPU剔除执行时间。
    pub full_bounds_visibility_plan_cpu_ns: u64,
    /// 原材质绑定、fine法线/control准备与暂存校核；不含PSO创建。
    pub full_material_normals_plan_cpu_ns: u64,
    /// 原Scene commit的CPU、驱动资源创建与Copy编码，不代表GPU执行完成。
    pub full_scene_commit_cpu_ns: u64,
    /// 同候选资产的terrain/LOD来源与几何资格验证，不含纹理计划。
    pub full_asset_validation_plan_cpu_ns: u64,
    /// 原纹理物理目录/格式/驻留和上传计划，不是实际GPU提交时间。
    pub full_asset_texture_plan_cpu_ns: u64,
    /// 原材质编译、控制图及网格目录验证/借用投影。
    pub full_asset_directory_plan_cpu_ns: u64,
    /// 原Lightmap receiver资格及实际mesh过滤；不含完整Scene计划。
    pub full_lightmap_receiver_plan_cpu_ns: u64,
    pub full_lightmap_texture_plan_cpu_ns: u64,
    /// 原最终Scene身份scope准入；PSO创建仍独立。
    pub full_identity_scope_cpu_ns: u64,
    /// Scene外层减上述互斥域及分页的余量：前置Asset/Lightmap/scope/计时胶水。
    pub full_scene_other_cpu_ns: u64,
    /// 分域包含关系错误或整数溢出的显式诊断；非零时禁止宣称分域总量闭合。
    pub full_scene_domain_overrun_cpu_ns: u64,
    pub lighting_update_cpu_ns: u64,
    /// Delta 兼容性、矩阵/状态/脏记录生成、排序与实例数值验证。
    pub delta_instance_plan_cpu_ns: u64,
    /// Delta 身份/位姿检查和真实世界 AABB 生成。
    pub delta_bounds_plan_cpu_ns: u64,
    pub delta_material_plan_cpu_ns: u64,
    pub delta_capacity_prepare_cpu_ns: u64,
    /// 增量/兼容计划后的实例缓存提交；不含冷装配 capture。
    pub instance_cache_commit_cpu_ns: u64,
    /// 权威 CPU 边界归并，独立于 GPU 空间森林 refit。
    pub delta_bounds_commit_cpu_ns: u64,
    /// 视口整理、附件和材质缺省准备、场景/可见性/Post参数编码，位于帧图计时之前。
    pub canvas_target_uniform_prepare_cpu_ns: u64,
}

/// 同一成功Full计划的互斥CPU分项，纳秒；不包含独立paging，也不是GPU时长。
/// 子域包含关系非法时overrun非零，零值不得当作成功零成本；旧/关闭时不产生此对象。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullGeometryPreparationDiagnostics {
    /// 原seed/Scene验证/CPU分派；Worker分支还包括本次候选消费胶水。
    pub seed_validate_dispatch_cpu_ns: u64,
    /// Inline本次builder减去原paging；Worker未调用builder时为None。
    pub build_scene_excluding_paging_cpu_ns: Option<u64>,
    /// 原alpha/作者selector/条件indirect目录与生成material、instance验证。
    pub author_indirect_validate_cpu_ns: u64,
    /// 原GeometryPages同页字节比较、容量/租约纯计划，不含GPU资源创建与上传。
    pub geometry_pages_plan_cpu_ns: u64,
    /// 非单调边界、paging越过builder或Worker混入paging的明确异常量。
    pub domain_overrun_cpu_ns: u64,
}
