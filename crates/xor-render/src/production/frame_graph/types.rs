//! 已准入版本的实际帧图状态；能力开关本身不能推导生产Pass存在。
use crate::PassId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ProductionPass {
    /// 实际编码环境卷积；空间mip在后端拆成独立Compute usage scope。
    EnvironmentCook,
    GpuVisibility,
    /// 局部灯表生成逐视图候选目录，随后由主图Fragment实际消费。
    LocalLightTiles,
    ShadowMap,
    HdrForward,
    BloomExtract,
    BloomBlurHorizontal,
    BloomBlurVertical,
    Tonemap,
    // 新variant后置，保留既有serde枚举序号与旧诊断身份。
    SeedSelection,
    OccluderDepth,
    HzbBuild,
    /// 实际逐视图LOD：Select/Count/Scan/Scatter/Args依次生成主图引用。
    GpuMeshLod,
    /// Tone后的感知空间FXAA及CAD直接Tone；宿主内容使用Load保留。
    SpatialAa,
    /// 独立于主视图的caster Count/Scan/Scatter/Args，后置保留旧序号。
    ShadowCasterSelection,
    /// 实际Args完成后压缩非空物理命令，再由主图读取packed/count。
    GpuDrawCount,
    /// 复用实际主图选择结果，生产Opaque／Mask最近表面的共享屏幕附件。
    ScreenSurface,
    /// 标准深度最近样本解析；深度、法线粗糙度和整数ID来自同一样本。
    ScreenSurfaceResolve,
    /// 全部当前选择和motion解析完成后捕获候选；仅提交回执能够发布为previous。
    TemporalCapture,
    /// 同真实Blend/工具覆盖和主深度生成保守响应。
    TemporalReactive,
    /// 多采样响应按max解析，禁止平均漏掉覆盖样本。
    TemporalReactiveResolve,
    /// 当前HDR与不可变late-input重建颜色，供唯一Bloom/Tone链消费。
    TemporalAa,
    /// 原Tiles之后建立完整XYZ非空word数量。
    LocalLightClusterCount,
    /// 有界多层exclusive scan及carry；实际分派数由后端记录。
    LocalLightClusterScan,
    /// 按源word升序写入完整目录，溢出cell仍Dense。
    LocalLightClusterScatter,
    /// 独立保存当前不透明背景与Reverse-Z最近深度。
    OpaqueSnapshot,
    /// 单view面积权roughness背景mip链。
    OpaquePyramid,
    /// 光学透射不修改作者alpha覆盖语义。
    GlassForward,
    /// 光学之后的既有普通Blend覆盖。
    HdrCoverageTransparent,
    /// 八影响Compute写同版实际VB，先于M1/Shadow/主图/Surface。
    Skinning,
    /// 独立于主可见集，逐Point/Spot面生成真实caster目录。
    LocalShadowCasterSelection,
    /// 标准深度Point六面/Spot单面，随后主图只读对应局部灯阴影。
    LocalShadowMap,
    /// 真实Surface解析后、HDR间接光前的空间遮蔽。
    ScreenAo,
    /// 同视图边界内深度/法线保边过滤；结果只供间接光读取。
    ScreenAoFilter,
    /// 同原HDR Ready源派生Charlie cube与E LUT，新增序号不改变旧Pass。
    SheenEnvironmentCook,
    /// 原共同帧已编码的候选材质Copy；无半成品Main读取。
    SceneUpload,
    /// 不可变原draw目录prefix真实Copy，随后camera读取同版forest cut。
    HlodCutUpload,
    /// 同原HDR程序与预算的assigned-HDR局部Cube连续recipe。
    ReflectionProbeCook,
    /// 同帧输出末置Texture→预付MAP_READ Buffer复制。
    OutputCapture,
    /// 固定步GPU模拟；仅共同提交后发布state。
    ParticleSimulation,
    /// 原子存活压紧与真实16B drawIndirect。
    ParticleCompact,
    /// 原HDR加法粒子，真实Depth只测不写。
    ParticleDraw,
    /// 原TAA反应源追加实际粒子覆盖，随后max解析。
    ParticleReactive,
    /// 同Context作者任务的实际初始化Copy、Compute和末置buffer读回。
    AuthorComputeUpload,
    AuthorCompute,
    AuthorComputeReadback,
    /// 同批有索引作者全屏RenderPass，不占用旧variant序号。
    AuthorFullscreen,
    /// TAA候选选色后、Bloom前的真实Scene HDR作者pass。
    AuthorScenePost,
}

pub type ProductionPassId = PassId;

/// 与实际生产MAX_VIEWPORTS一致；NoRender须使用Disabled而不是零视图Render。
pub const MAX_OCCLUSION_GRAPH_VIEWS: usize = 16;

/// 只由已完成联合准入的实际M1 producer给出；不是未来M2消费者开关。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OcclusionGraphState {
    #[default]
    Disabled,
    Render {
        seed_nonempty: bool,
        view_count: usize,
    },
}

impl OcclusionGraphState {
    pub(super) fn validate(self) -> Result<(), super::ProductionGraphError> {
        match self {
            Self::Render { view_count, .. }
                if !(1..=MAX_OCCLUSION_GRAPH_VIEWS).contains(&view_count) =>
            {
                Err(super::ProductionGraphError::InvalidGraph(
                    "实际遮挡producer视图数必须为1..=16；NoRender使用Disabled".into(),
                ))
            }
            _ => Ok(()),
        }
    }
}

/// 只描述已准入且本帧有实际LOD分派的状态；requested配置不能代替它。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MeshLodGraphState {
    #[default]
    Disabled,
    Render,
}

/// 已验证、可直接驱动后端编码的Pass顺序及对应的实际生产状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledProductionGraph {
    pub(super) compute: std::sync::Arc<super::ComputeGraphLayout>,
    pub(super) fullscreen: std::sync::Arc<super::FullscreenGraphLayout>,
    pub(super) wind: Option<super::WindGraphBuffer>,
    pub(super) shelter: Option<(u64, u64)>,
    pub(super) cloud_volume: Option<u64>,
    pub(super) terrain: std::sync::Arc<super::TerrainGraphLayout>,
    pub(super) particles: std::sync::Arc<super::ParticleGraphLayout>,
    pub(super) lightmaps: std::sync::Arc<super::LightmapGraphLayout>,
    pub(super) hlod: std::sync::Arc<super::HlodGraphLayout>,
    pub(super) reflection_probes: std::sync::Arc<super::ReflectionProbeGraphLayout>,
    pub(super) spatial_coarse: std::sync::Arc<super::SpatialCoarseGraphLayout>,
    pub(super) texture_streaming: std::sync::Arc<super::TextureStreamingGraphLayout>,
    pub(super) passes: Vec<ProductionPass>,
    pub(super) environment: EnvironmentGraphState,
    pub(super) environment_batch: Option<super::EnvironmentBatchGraphPlan>,
    pub(super) occlusion: OcclusionGraphState,
    pub(super) mesh_lod: MeshLodGraphState,
    /// 由获准渲染器配置描述主图附件；不是外部UI采样数。
    pub(super) scene_msaa: super::super::SceneMsaaMode,
    /// 完整实际容量目录；图读取足迹保守覆盖所有页，不持GPU资源owner。
    pub(super) geometry_pages: std::sync::Arc<[super::GeometryGraphPage]>,
    pub(super) shadow_families: std::sync::Arc<[super::ShadowGraphFamily]>,
    /// 当前／未来获准材质描述；源语义复用不等同Texture/Uniform allocation相同。
    pub(super) materials: std::sync::Arc<super::MaterialGraphLayout>,
    pub(super) shadow_casters: std::sync::Arc<super::ShadowCasterGraphLayout>,
    pub(super) shadow_csm: std::sync::Arc<super::ShadowCsmGraphLayout>,
    pub(super) draw_count: std::sync::Arc<super::DrawCountGraphLayout>,
    pub(super) auxiliary_outputs: std::sync::Arc<super::AuxiliaryGraphLayout>,
    pub(super) temporal: std::sync::Arc<super::TemporalGraphLayout>,
    pub(super) temporal_color: std::sync::Arc<super::TemporalColorGraphLayout>,
    pub(super) scene_post: std::sync::Arc<super::ScenePostGraphLayout>,
    pub(super) temporal_color_sources: Option<super::TemporalColorGraphSources>,
    pub(super) glass: std::sync::Arc<super::GlassGraphLayout>,
    pub(super) glass_sources: Option<super::GlassGraphSources>,
    pub(super) skinning: std::sync::Arc<super::SkinningGraphLayout>,
    pub(super) sheen: std::sync::Arc<super::SheenGraphLayout>,
    pub(super) screen_ao: std::sync::Arc<super::ScreenAoGraphLayout>,
    pub(super) local_shadows: std::sync::Arc<super::LocalShadowGraphLayout>,
    pub(super) occlusion_queries: std::sync::Arc<super::OcclusionQueryGraphLayout>,
    pub(super) local_light_directory: std::sync::Arc<super::LocalLightDirectoryGraphLayout>,
}

/// 环境资源在本次编码时的实际生产状态；Ready并不表示质量或产品验收完成。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EnvironmentGraphState {
    #[default]
    Legacy,
    Fallback,
    Ready,
    Cook {
        dfg_required: bool,
    },
    /// 分帧更新只读取完整active；candidate仅为本批的Copy/Compute访问。
    Bounded {
        active_version_id: u64,
        candidate_generation: u64,
        batch_id: u64,
        cook_required: bool,
    },
}
