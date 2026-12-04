//! 不把 CPU 计时冒充 GPU 计时的生产诊断快照。

use super::{
    CpuPassTiming, GpuFrameTiming, GpuTimingCoverage, ProductionPass, RenderWorkStats,
    SceneBufferMemory,
};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "status", content = "duration_ms", rename_all = "snake_case")]
pub enum GpuTimingStatus {
    /// 当前共享设备未启用时间戳查询能力。
    Unavailable,
    /// GPU 时间戳已启用，但本帧回读尚未完成。
    Pending,
    /// 本次轮询最新返回样本的生产 GPU 时间（毫秒）；样本帧号见 gpu_samples。
    /// 未返回新样本时必须是 Pending，不重复提供上一帧读数。
    Available(f32),
}

mod capabilities;
pub use capabilities::RendererCapabilities;
mod scene_programs;
pub use scene_programs::SceneProgramDiagnostics;
mod lightmap;
mod particles;
pub use particles::ParticleDiagnostics;
mod shared_surface;
pub use lightmap::LightmapFrameDiagnostics;
pub use shared_surface::{FrameAttachmentPoolDiagnostics, SharedSurfaceDiagnostics};

/// 最近绘制帧的事实与独立上传流快照；上传跨度不借绘制帧号冒充归属。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProductionFrameDiagnostics {
    #[serde(default)]
    pub lightmap: LightmapFrameDiagnostics,
    /// 粒子固定步prepare事实与真正submitted序号分开；不表示GPU完成或活动数。
    #[serde(default)]
    pub particles: ParticleDiagnostics,
    #[serde(default)]
    pub attachment_pool: FrameAttachmentPoolDiagnostics,
    #[serde(default)]
    pub shared_surface: SharedSurfaceDiagnostics,
    /// 受控惰性程序族的真实创建/复用和编译额度；范围见类型说明。
    #[serde(default)]
    pub scene_programs: SceneProgramDiagnostics,
    /// 当前/旧读者持有附件逻辑容量，历史报告缺失时保持零/未知来源。
    #[serde(default)]
    pub frame_target_memory: super::FrameTargetMemory,
    /// 常驻材质完整mip与旧读者逻辑费用，记录有效性独立于旧报告默认0。
    #[serde(default)]
    pub resident_texture_memory: super::ResidentTextureMemory,
    /// 最近联合准入的纹理质量及实际48B采样Uniform；不表示GPU完成。
    #[serde(default)]
    pub texture_residency: super::MaterialTextureResidencyDiagnostics,
    #[serde(default)]
    pub texture_streaming: super::MaterialTextureStreamingDiagnostics,
    /// 共享VB/IB全部活版本，不包含对象/Visibility/LOD的其他Buffer或真实VRAM。
    #[serde(default)]
    pub geometry_buffer_memory: super::GeometryBufferMemory,
    /// 可见性全部存活版本费用；历史报告默认不表示已测零。
    #[serde(default)]
    pub visibility_buffer_memory: super::VisibilityBufferMemory,
    #[serde(default)]
    pub scene_table_buffer_memory: super::SceneTableBufferMemory,
    #[serde(default)]
    pub mesh_lod_buffer_memory: super::MeshLodBufferMemory,
    pub frame_index: u64,
    /// 最高已分配的上传跨度编号；不是已提交、已完成或GPU时间。
    /// 新renderer为Some(0)，旧报告缺失为None；允许取消/无查询能力造成编号空洞。
    #[serde(default)]
    pub upload_index: Option<u64>,
    pub passes: Vec<ProductionPass>,
    /// 经宿主 visible/renderable 标志筛选的提交对象数，尚不是 GPU 剔除结果。
    pub visible_objects: u32,
    pub shadow_casters: u32,
    pub active_lights: u32,
    /// 本编码帧实际灯表上传、逐视图候选容量和Forward+执行事实。
    #[serde(default)]
    pub local_lighting: super::LocalLightingDiagnostics,
    /// 当前申请/选中局部影和实际活版本费用；active独立标示本帧消费许可。
    #[serde(default)]
    pub local_shadows: super::LocalShadowDiagnostics,
    /// 环境实际Cook/Copy与逻辑资源版本容量，不等同物理显存。
    #[serde(default)]
    pub environment: super::EnvironmentDiagnostics,
    /// M1实际编码与显式M2当前帧查询；候选数不当GPU可见数。
    #[serde(default)]
    pub occlusion_producer: super::OcclusionProducerDiagnostics,
    pub draw_calls: u32,
    /// CPU 已知的直接绘制三角数；间接绘制实际 primitive 未回读，见 work.indirect_indexed_draw_calls。
    pub triangles: u64,
    pub resident_textures: u32,
    pub resident_meshes: u32,
    /// 当前资源绑定组数，不是源材质资产或参数数目。
    pub resident_materials: u32,
    /// 当前 Storage 参数表实际引用的不同数值行数；属性降级为 0。
    #[serde(default)]
    pub resident_material_parameters: u32,
    /// 本帧编码前是否重建了 Canvas CPU 场景网格。
    pub scene_mesh_rebuilt: bool,
    /// 本帧编码前是否更新了场景灯光状态。
    pub scene_lighting_updated: bool,
    /// 本帧编码前写入 GPU 顶点缓冲的字节数。
    pub uploaded_vertex_bytes: u64,
    /// 本帧编码前写入 GPU 索引缓冲的字节数。
    pub uploaded_index_bytes: u64,
    /// 实例数据上传字节，独立于顶点和索引上传。
    pub uploaded_instance_bytes: u64,
    /// 当前帧世界 AABB 的上传，按对象槽位去重；不混入变换/外观上传统计。
    #[serde(default)]
    pub uploaded_bounds_bytes: u64,
    /// 当前版本可见索引/目录/参数/偏移资源容量；不代表所有在途版本总量。
    #[serde(default)]
    pub visibility_capacity_bytes: u64,
    /// 材质参数的上传字节；Storage 的帧内复制或属性降级的映射初始化。
    #[serde(default)]
    pub uploaded_material_parameter_bytes: u64,
    /// 参数表扩容时 GPU 到 GPU 的旧数据复制字节；独立于 CPU 上传和光栅 GPU 计时。
    #[serde(default)]
    pub copied_material_parameter_bytes: u64,
    /// Storage 材质参数表的 queue 写入次数；帧内复制和属性初始化不计入。
    #[serde(default)]
    pub material_parameter_write_calls: u32,
    /// Storage 材质参数上传的实际暂存 Copy 次数；批量路径复制到 GPU 补丁区。
    #[serde(default)]
    pub material_parameter_copy_commands: u32,
    /// 本帧暂存Copy字节，含相机/后处理和纹理padding行；不含GPU到GPU复制。
    #[serde(default)]
    pub frame_upload_bytes: u64,
    /// 本帧缓冲与纹理上传实际编码的暂存Copy次数。
    #[serde(default)]
    pub frame_upload_copy_commands: u32,
    /// 资源上传阶段实际 GPU 分散写入分派；独立于帧图可见性分派。
    #[serde(default)]
    pub upload_scatter_dispatches: u32,
    #[serde(default)]
    pub upload_scatter_written_bytes: u64,
    /// 当前编码帧占用的 GPU 补丁区；也计入上传池总保留容量。
    #[serde(default)]
    pub upload_scatter_capacity_bytes: u64,
    #[serde(default)]
    pub replayed_upload_scatter_dispatches: u32,
    /// 本编码帧占用的暂存容量；在 GPU 完成映射回调前不能复用。
    #[serde(default)]
    pub frame_staging_capacity_bytes: u64,
    /// 本渲染器上传池总保留容量，包含 CPU 暂存/GPU 补丁的本帧、在途和空闲块。
    #[serde(default)]
    pub upload_pool_reserved_bytes: u64,
    /// 更早未完成编码帧的 GPU 上传重放字节；不重复计入 CPU 上传。
    #[serde(default)]
    pub replayed_upload_bytes: u64,
    /// 更早上传及扩容复制的实际重放命令数。
    #[serde(default)]
    pub replayed_upload_copy_commands: u32,
    /// 本帧实际创建的材质 BindGroup 数量；稳定绑定的数值编辑为 0。
    #[serde(default)]
    pub material_bind_groups_created: u32,
    /// 本帧实际更新记录数；四表路径按 GPU 对象去重，属性降级按绘制实例计数。
    pub instance_records_updated: u32,
    /// 本帧实例脏区间的 GPU 写入次数。
    pub instance_write_calls: u32,
    /// 整理/提交实例缓冲脏区的 CPU 时间；不含宿主提取、矩阵准备、边界或 GPU 等待。
    #[serde(default)]
    pub instance_buffer_update_cpu_ns: u64,
    /// 整理/排序世界边界脏行及编码上传的 CPU 时间；不含边界生成、refit 或 GPU 等待。
    #[serde(default)]
    pub bounds_buffer_update_cpu_ns: u64,
    /// 完整来源/资产变更是否重建了 CPU 世界边界归并树；尚不是 HISM。
    #[serde(default)]
    pub scene_bounds_rebuilt: bool,
    /// 本帧因位姿改变实际重算世界边界的源对象数。
    #[serde(default)]
    pub bounds_objects_updated: u32,
    /// 向上归并实际访问的节点数；不包含 GPU 剔除或绘制次数。
    #[serde(default)]
    pub bounds_nodes_visited: u32,
    #[serde(default)]
    pub spatial: super::SpatialFrameDiagnostics,
    #[serde(default)]
    pub hlod: super::hlod::HlodFrameDiagnostics,
    /// CPU 准备事实；旧报告未采集时 recorded=false。
    #[serde(default)]
    pub preparation: super::SceneCpuPreparationDiagnostics,
    /// 当前常驻场景缓冲的分项容量；不表示驱动或应用总资源预算。
    pub scene_buffer_memory: SceneBufferMemory,
    /// 本帧编码前因容量不足重新创建的场景缓冲数量。
    pub scene_buffer_reallocations: u32,
    /// CPU 侧命令编码耗时，不代表 GPU 执行耗时。
    pub cpu_encode_time_us: u64,
    /// 本编码帧实际执行的阶段工作量与 CPU 时间。
    pub cpu_pass_timings: Vec<CpuPassTiming>,
    pub work: RenderWorkStats,
    pub gpu_timing: GpuTimingStatus,
    /// 本次非阻塞轮询返回的全部新样本；允许来自较早帧，不重复旧样本。
    pub gpu_samples: Vec<GpuFrameTiming>,
    pub gpu_timing_coverage: GpuTimingCoverage,
    /// 渲染Pass前的实际聚合上传/重放GPU跨度；含其它资源域，Copy不在Cook父查询内。
    #[serde(default)]
    pub upload_gpu_samples: Vec<GpuFrameTiming>,
    #[serde(default)]
    pub upload_gpu_timing_coverage: GpuTimingCoverage,
    pub capabilities: RendererCapabilities,
}

mod defaults;
mod queries;
#[cfg(test)]
mod tests;
