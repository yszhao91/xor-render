//! 保持历史公共 API 稳定的统一重导出。

pub use crate::advanced_post_processing::{
    BloomPass, HDRConfig, PostProcessPipeline, SSAOPass, TAAPass, TonemapOperator, Tonemapper,
};
pub use crate::batch_renderer::{
    BatchRenderer, BatchStats, RenderBatch, RenderObject, MAX_BATCH_SIZE,
};
pub use crate::bind_group::{
    BindGroup, BindGroupEntry, BindGroupLayout, BindGroupLayoutEntry, BindGroupManager,
    BindingResource, BindingType, ShaderStage as BindGroupShaderStage,
};
pub use crate::brdf::{
    calculate_f0, cook_torrance_brdf, distribution_ggx, fresnel_schlick, geometry_smith,
    lambert_brdf, Vec3,
};
pub use crate::camera::{Camera, OrthographicParams, PerspectiveParams, ProjectionType};
pub use crate::context::{RenderContext, RenderDevice};
pub use crate::gpu_buffer::{BufferDescriptor, BufferHandle, BufferUsage, GpuBufferManager};
pub use crate::gpu_profiler::{GpuMarker, GpuProfiler, GpuQueryId, GpuReport, RenderStats};
pub use crate::ibl::{
    estimate_ibl_preview, generate_brdf_preview_lut, IblDiffuse, IblEnvironment, IblSpecular,
};
pub use crate::instance_buffer::{InstanceBufferHandle, InstanceBufferManager, InstanceData};
pub use crate::light::{
    AmbientLight, DirectionalLight, Light, LightColor, LightType, PointLight, SpotLight,
};
pub use crate::light_attenuation::{AttenuationModel, AttenuationPresets, LightAttenuation};
pub use crate::light_probe::{LightProbe, LightProbeGrid, SphericalHarmonics};
pub use crate::light_volume::{LightVolume, LightVolumeShape};
pub use crate::material::{Material, MaterialProperties, TextureHandle};
pub use crate::material_presets::{DielectricPresets, MetalPresets, SpecialPresets};
pub use crate::material_system::{MaterialInstance, MaterialParameterValue, MaterialSystem};
pub use crate::material_type::{AlphaMode, MaterialType};
pub use crate::material_variant::{
    MaterialLodLevel, MaterialVariant, MaterialVariantFlag, MaterialVariantManager,
};
pub use crate::mesh_builder::MeshBuilder;
pub use crate::mesh_renderer::{MeshData, MeshRenderer, MeshRendererStats, Renderable};
pub use crate::pbr_material::PbrMaterial;
pub use crate::pipeline_state::{
    BlendFactor, BlendOp, BlendState, CompareFunc, CullMode, DepthStencilState, FrontFace,
    RasterizerState,
};
pub use crate::post_process::{
    BloomParams, ChromaticAberrationParams, ColorGradingParams, FilmGrainParams, PostProcessEffect,
    PostProcessStack, ToneMappingOperator, ToneMappingParams, VignetteParams,
};
pub use crate::render_graph::{
    AccessMode, PassDesc, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType,
};
pub use crate::render_pass::{
    ClearColor, ColorAttachment, DepthAttachment, LoadOp, RenderPass, Scissor, StoreOp, Viewport,
};
pub use crate::render_pipeline::{RenderFramePlan, RenderPipeline, RenderPipelineStats};
pub use crate::shader::{ShaderModule, ShaderSource, ShaderStage};
pub use crate::shader_cache::ShaderCache;
pub use crate::shader_compiler::{
    CompilerStats, ShaderCompileOptions, ShaderCompileResult, ShaderCompiler,
};
pub use crate::shadow_map::{
    CascadedShadowMap, CubeShadowMap, ShadowMap, ShadowMapConfig, ShadowMapType,
};
pub use crate::skybox::{
    CubemapSkybox, EquirectangularSkybox, ProceduralSkyParams, ProceduralSkybox, Skybox, SkyboxType,
};
pub use crate::texture::{AddressMode, FilterMode, SamplerDescriptor, TextureFormat, TextureUsage};
pub use crate::texture_manager::{Texture, TextureDescriptor, TextureManager};
pub use crate::vertex::Vertex;
pub use crate::volumetric_light::{VolumetricLight, VolumetricLightConfig, VolumetricLightType};
