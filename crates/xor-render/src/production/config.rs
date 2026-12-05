//! 生产渲染器质量与后处理配置。

#[path = "debug_view.rs"]
mod debug_view;
pub use debug_view::DebugViewMode;
mod quality;
pub use quality::{ShadowQuality, TonemapOperator};

/// Bloom 配置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomConfig {
    pub enabled: bool,
    pub threshold: f32,
    pub knee: f32,
    pub intensity: f32,
}

impl Default for BloomConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold: 1.0,
            knee: 0.5,
            intensity: 0.10,
        }
    }
}

/// 编辑器与游戏共享的 Production Renderer 1.0 配置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProductionRendererConfig {
    /// 原主图调试数据；默认Lit，CAD保持精密显示，数据模式不累积时序历史。
    pub debug_view: DebugViewMode,
    /// 作者静态组合代理；精密编辑始终消费原件。
    pub hlod_mode: super::HlodMode,
    /// 内置惰性 Scene 程序及按需表面变体保留的 PSO 上限；默认128，零禁止冷准备。
    /// 不包含基础Scene/Post/环境卷积，不按对象或材质生成变体；不静默抬高额度。
    pub scene_optional_pipeline_limit: u32,
    /// 上传池总容量上限；含 CPU 暂存与 GPU 补丁的空闲、未提交和在途块，不含场景资源。
    /// 耗尽时返回可重试错误，禁止热路径等待 GPU 或无限分配。
    pub upload_staging_budget_bytes: u64,
    /// 未完成上传帧的上限，约束日志与编码依赖；默认 8，合法范围 1..=64。
    pub max_pending_upload_frames: u32,
    /// 原生合规设备的GPU筛选与间接绘制；级联阴影使用独立caster目录。
    /// CAD与混色边线保留有序直接路径，默认单图没有opt-in时沿原直接阴影。
    pub gpu_visibility: bool,
    /// 显式选择空间 BVH 遍历；需要实际八个 Compute Storage，否则线性降级。
    /// 默认线性，空间策略的默认切换需按可见率/变化率的设备成本证据制定。
    pub gpu_spatial_visibility: bool,
    /// 默认只refit；显式Incremental才分批重整并允许根级CPU粗筛。
    pub spatial_maintenance: super::SpatialMaintenanceMode,
    /// 不提高原visibility全活版本预算；关闭时非法预设也必须拒绝。
    pub spatial_maintenance_settings: super::SpatialMaintenanceSettings,
    /// 静态显式LOD逐实例/逐view GPU路由；首次成本和产品验收前默认关闭。
    pub gpu_mesh_lod: bool,
    /// 连续兼容批次的GPU多绘制提交；需闭合设备域、实际feature及正确实例索引合同。
    /// 默认关闭，启用只表示减少API提交，性能收益须另行测量。
    pub gpu_multi_draw: bool,
    /// 作者局部几何误差的屏幕像素阈值；非有限或非正值须在纯准入阶段拒绝。
    pub mesh_lod_screen_error_pixels: f32,
    /// 当前帧Opaque真实Depth/HZB观察producer；不改变主图可见列表，默认关闭。
    pub gpu_occlusion_producer: bool,
    /// 显式读取同帧M1 HZB的GPU可见性消费者；默认关闭，需producer和GPU visibility。
    /// 当前Native有界数值域保守保留未知/形变/近面对象；正式运行包由V20显式保存；旧包解码保持关闭。
    pub gpu_occlusion_culling: bool,
    /// producer本域全部活版本逻辑容量；不等同VRAM，不计外部Scene缓冲。
    pub occlusion_producer_budget_bytes: u64,
    /// 实验性大批稀疏字段 GPU 写入；未完成成本验证前默认使用原有 Copy。
    pub gpu_scatter_uploads: bool,
    /// 超过四盏局部灯时采用真实逐视图 Forward+；能力不足必须拒绝，禁止静默截断。
    pub gpu_local_lights: bool,
    /// 在XY候选集合之外按真实视空间深度相交32层；成本验收前默认关闭。
    pub gpu_local_light_depth: bool,
    /// 显式选择非空word目录；默认关闭，且仅depth开启时生效。
    /// 净成本须按目标设备/场景测量；当前V1–12运行包不承载该实验开关。
    pub gpu_local_light_directory: bool,
    /// 允许实际设备支持的HDR环境生成；场景仍默认Preview，不自动冷Cook。
    pub gpu_environment_ibl: bool,
    /// 环境源/卷积/参数/旧编码读者的逻辑额度，不是驱动VRAM。
    pub environment_budget_bytes: u64,
    /// 整次环境生成的算法评估上限；每dispatch另限4Mi，不推导GPU毫秒。
    pub environment_max_evaluations: u64,
    /// 构造后固定的HDR更新调度策略；分帧不降低画质，尚待成本验收才改变默认。
    pub environment_update_policy: super::EnvironmentUpdatePolicy,
    /// 灯表/目录/参数所有存活版本的逻辑容量预算，含编码和重放读者；不是全资源VRAM。
    pub local_lighting_budget_bytes: u64,
    /// 帧附件所有存活版本的逻辑容量上限；含未提交/在途读者，不是驱动VRAM。
    /// 默认1GiB在场景MSAA关闭时可容纳4K/Bloom/4096阴影三个版本；重配先联合准入。
    pub target_budget_bytes: u64,
    /// 材质纹理全部mip、fallback和旧读者版本的逻辑容量；不是驱动物理VRAM。
    /// 默认1GiB，零额度保持零，重载必须整体容纳旧新峰值。
    pub resident_texture_budget_bytes: u64,
    /// 材质纹理显式驻留质量；零最大尺寸保留到纯预检拒绝，不隐式恢复Full。
    pub material_texture_residency: super::MaterialTextureResidencyPolicy,
    /// Auto的软驻留目标、有界上传与需求滞回；休眠作者预设也保真。
    pub material_texture_streaming: super::MaterialTextureStreamingSettings,
    /// 默认RGBA8；BC7只消费已Cook的派生，实际Device与合法作者尾共同决定准入。
    pub material_texture_encoding: super::MaterialTextureEncodingPolicy,
    /// 几何顶点/三角形与边线索引所有仍被资源或编码读者持有版本的逻辑容量。
    /// 默认1.25GiB，适配大规模生产场景；保留零与低额度，不包含对象/可见性表或驱动物理VRAM。
    pub geometry_budget_bytes: u64,
    /// 单个实际VB/IB页的目标描述容量，另受实际Device.max_buffer_size限制。
    /// 默认16MiB；零或无法容纳完整primitive的低额度保持明确拒绝，不静默抬高。
    pub geometry_page_bytes: u64,
    /// 对象四表、材质参数、bounds、属性降级及其所有缓存/旧命令版本逻辑容量。
    pub scene_table_budget_bytes: u64,
    /// 独立LOD域全部托管缓冲活版本容量；不与Visibility额度混同。
    pub mesh_lod_budget_bytes: u64,
    /// 没有启用灯时使用兼容预览太阳；物理照明/无灯输出可以显式关闭。
    pub default_directional_light_when_empty: bool,
    /// 可见性固定参数、六个目录缓冲与空间树全部活版本逻辑容量上限。
    pub visibility_budget_bytes: u64,
    pub shadow_quality: ShadowQuality,
    /// 默认单图；显式级联按每层原分辨率与真实设备/预算严格准入。
    pub directional_shadow_mode: super::DirectionalShadowMode,
    /// 休眠预设也保真；非法数值不得通过sanitized静默更正。
    pub shadow_cascades: super::ShadowCascadeSettings,
    pub shadow_depth_bias: i32,
    pub shadow_normal_bias: f32,
    /// 曝光值 EV；正值提高亮度，负值降低亮度。
    pub exposure_ev: f32,
    pub tonemap: TonemapOperator,
    pub bloom: BloomConfig,
    /// 空间AA默认关闭；Fxaa仅过滤非CAD生产画布，配置在构造后固定。
    pub spatial_aa: super::SpatialAaMode,
    /// HDR时序抗锯齿默认关闭；仅Scene3D/Game使用，CAD保留精确原采样。
    pub temporal_aa: super::TemporalAaMode,
    /// 有限屏幕空间AO；只作用于非CAD视图的间接光，构造后固定。
    pub screen_ao: super::ScreenAoMode,
    /// 关闭时也保留并严格验证作者的世界单位预设。
    pub screen_ao_settings: super::ScreenAoSettings,
    /// 默认关闭的几何高光过滤；Scene/Game显式生效，CAD保持原作者细节。
    pub specular_aa: super::SpecularAaMode,
    /// 关闭模式也保留并严格验证；sanitized不得修正非法预设。
    pub specular_aa_settings: super::SpecularAaSettings,
    /// 场景几何采样独立于宿主UI；4×需要实际设备格式准入，构造后固定。
    pub scene_msaa: super::SceneMsaaMode,
}

impl ProductionRendererConfig {
    /// 把外部配置限制到着色器与 GPU 资源允许的安全范围。
    pub fn sanitized(mut self) -> Self {
        self.upload_staging_budget_bytes = self.upload_staging_budget_bytes.max(65536);
        self.max_pending_upload_frames = self.max_pending_upload_frames.clamp(1, 64);
        self.shadow_depth_bias = self.shadow_depth_bias.clamp(0, 32);
        self.shadow_normal_bias = self.shadow_normal_bias.clamp(0.0, 0.05);
        self.exposure_ev = self.exposure_ev.clamp(-12.0, 12.0);
        self.bloom.threshold = self.bloom.threshold.clamp(0.0, 32.0);
        self.bloom.knee = self.bloom.knee.clamp(0.001, 8.0);
        self.bloom.intensity = self.bloom.intensity.clamp(0.0, 4.0);
        self
    }

    /// 禁用阴影沿原D2回退；作者级联预设仍保存但不新建数组或Uniform。
    pub const fn uses_shadow_cascades(self) -> bool {
        self.shadows_enabled()
            && !matches!(
                self.directional_shadow_mode,
                super::DirectionalShadowMode::Single
            )
    }

    /// 实际有效层数；用于descriptor和预算，不代替作者mode身份。
    pub const fn shadow_cascade_count(self) -> u32 {
        if self.uses_shadow_cascades() {
            self.directional_shadow_mode.cascade_count()
        } else {
            1
        }
    }

    pub const fn shadows_enabled(self) -> bool {
        !matches!(self.shadow_quality, ShadowQuality::Disabled)
    }
}

impl Default for ProductionRendererConfig {
    fn default() -> Self {
        Self {
            debug_view: DebugViewMode::Lit,
            hlod_mode: super::HlodMode::Disabled,
            scene_optional_pipeline_limit: 128,
            upload_staging_budget_bytes: 512 * 1024 * 1024,
            max_pending_upload_frames: 8,
            gpu_visibility: true,
            gpu_spatial_visibility: false,
            spatial_maintenance: super::SpatialMaintenanceMode::RefitOnly,
            spatial_maintenance_settings: Default::default(),
            gpu_mesh_lod: false,
            gpu_multi_draw: false,
            mesh_lod_screen_error_pixels: 1.0,
            gpu_occlusion_producer: false,
            gpu_occlusion_culling: false,
            occlusion_producer_budget_bytes: 512 * 1024 * 1024,
            gpu_scatter_uploads: false,
            gpu_local_lights: true,
            gpu_local_light_depth: false,
            gpu_local_light_directory: false,
            gpu_environment_ibl: true,
            environment_budget_bytes: 256 * 1024 * 1024,
            environment_max_evaluations: 192 * 1024 * 1024,
            environment_update_policy: super::EnvironmentUpdatePolicy::Immediate,
            local_lighting_budget_bytes: 64 * 1024 * 1024,
            target_budget_bytes: 1024 * 1024 * 1024,
            resident_texture_budget_bytes: 1024 * 1024 * 1024,
            material_texture_residency: super::MaterialTextureResidencyPolicy::Full,
            material_texture_streaming: Default::default(),
            material_texture_encoding: super::MaterialTextureEncodingPolicy::Rgba8,
            geometry_budget_bytes: 1280 * 1024 * 1024,
            geometry_page_bytes: 16 * 1024 * 1024,
            scene_table_budget_bytes: 512 * 1024 * 1024,
            mesh_lod_budget_bytes: 256 * 1024 * 1024,
            default_directional_light_when_empty: true,
            visibility_budget_bytes: 256 * 1024 * 1024,
            shadow_quality: ShadowQuality::Medium,
            directional_shadow_mode: super::DirectionalShadowMode::Single,
            shadow_cascades: super::ShadowCascadeSettings::default(),
            shadow_depth_bias: 2,
            shadow_normal_bias: 0.003,
            exposure_ev: 0.0,
            tonemap: TonemapOperator::Aces,
            bloom: BloomConfig::default(),
            spatial_aa: super::SpatialAaMode::Disabled,
            temporal_aa: super::TemporalAaMode::Disabled,
            screen_ao: super::ScreenAoMode::Disabled,
            screen_ao_settings: super::ScreenAoSettings::default(),
            specular_aa: super::SpecularAaMode::Disabled,
            specular_aa_settings: super::SpecularAaSettings::default(),
            scene_msaa: super::SceneMsaaMode::Disabled,
        }
    }
}

#[cfg(test)]
mod tests;
