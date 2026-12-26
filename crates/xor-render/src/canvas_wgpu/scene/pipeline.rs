//! Production Renderer 1.0 的场景、阴影与材质管线。

use super::environment::EnvironmentPipelineFlavor;

mod author;
pub(in crate::canvas_wgpu::scene) mod bindings;
mod coating;
pub(in crate::canvas_wgpu::scene) mod contours;
pub(in crate::canvas_wgpu::scene) mod glass;
pub(in crate::canvas_wgpu::scene) mod main_layers;
pub(super) mod source_glass;
mod specular;
pub(in crate::canvas_wgpu::scene) use author::AuthorCandidate;
pub(in crate::canvas_wgpu::scene) use main_layers::MainLayerCandidate;
pub(in crate::canvas_wgpu) use main_layers::MainLayerDemand;
mod source_lightmap;
mod source_probes;
pub(super) mod source_surface_layers;
pub(in crate::canvas_wgpu::scene) use coating::CoatingCandidate;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use source_surface_layers::compose as test_author_family_source;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use source_surface_layers::compose_with_probes as test_probe_family_source;
pub(in crate::canvas_wgpu::scene) use specular::SpecularCandidate;
pub(in crate::canvas_wgpu) use specular::SpecularDemand;
pub(in crate::canvas_wgpu::scene) mod feedback;
mod initialization;
pub(super) mod lighting_layout;
mod lighting_layout_local;
pub(super) mod material_evaluation;
pub(super) mod moon;
pub(in crate::canvas_wgpu::scene) mod native_lines;
mod normal_moment_limits;
pub(super) mod passes;
pub(super) mod precipitation;
pub(super) mod sampled_pbr;
#[cfg(debug_assertions)]
pub(super) mod shader_study;
/// 在链接原生材质前统一完成设备相关的几何覆盖与动态天空组0变体。
pub(in crate::canvas_wgpu::scene) fn finalize_surface_source(
    device: &wgpu::Device,
    source: &str,
) -> String {
    let source = super::shelter::compose(
        super::cloud_volume::compose(
            super::cloud_volume::solar_receiver(
                super::surface_memo::receiver(
                    super::alpha_coverage::source::finalize(device, source),
                    &device.limits(),
                ),
                &device.limits(),
            ),
            &device.limits(),
        ),
        &device.limits(),
    );
    #[cfg(debug_assertions)]
    let source = shader_study::instrument(source);
    source
}

pub(super) mod raster;
mod shadow_cascade_limits;
mod shadow_raster;
mod sky;
pub(super) use sky::sky_common;
mod transparency;
use raster::{ShadowPipelines, SurfacePipelines};
pub(super) use transparency::TransparentPipelines;

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu) struct ScenePipelines {
    /// 保留实际生产module，M1借用同一位置函数；不在每帧重编。
    pub(super) shader: wgpu::ShaderModule,
    /// 标准内建模块的最终正文；专门化保留雾、覆盖与采样策略，专用reference布局不入选。
    pub(super) builtin_source: Option<std::sync::Arc<str>>,
    /// 原同一Layout保活给M1缺槽工厂；没有另建布局或跨Renderer缓存。
    pub(super) scene_layout: wgpu::PipelineLayout,
    pub(super) scene_msaa: crate::production::SceneMsaaMode,
    pub(super) shadow_depth_bias: i32,
    pub(super) shadow_reset: wgpu::RenderPipeline,
    pub(super) visible: Option<super::visibility::VisiblePipelines>,
    pub(super) storage_instances: bool,
    pub(super) surface_memo: bool,
    pub(super) split: Option<super::split_light::Program>,
    pub(super) shader_target: Option<xor_xsl::shader_module::ShaderModuleTarget>,
    /// 实际Shader质量族；运行足迹不冒充两统计Texture的布局。
    pub(super) material_quality: crate::production::SpecularAaMode,
    pub(super) sky: wgpu::RenderPipeline,
    pub(super) moon: Option<moon::MoonPipeline>,
    pub(super) sky_environment_layout: Option<wgpu::BindGroupLayout>,
    pub(super) cad_background: wgpu::RenderPipeline,
    pub(super) precipitation: Option<wgpu::RenderPipeline>,
    pub(super) precipitation_coverage: Option<wgpu::RenderPipeline>,
    pub(super) surface: SurfacePipelines,
    pub(super) contours: contours::ContourPrograms,
    coating: Option<coating::CoatingPipelines>,
    specular: [Option<coating::CoatingPipelines>; 2],
    glass: [Option<glass::GlassFamily>; 4],
    main_layers: [Option<Box<main_layers::MainLayerFamily>>; 512],
    pub(in crate::canvas_wgpu::scene) author_programs: author::AuthorPrograms,
    pub(super) transparent: Option<transparency::TransparentPipelines>,
    pub(super) authored_lines: Option<wgpu::RenderPipeline>,
    pub(super) feedback_face: Option<wgpu::RenderPipeline>,
    pub(super) edges: wgpu::RenderPipeline,
    pub(super) highlight_edges: wgpu::RenderPipeline,
    pub(super) owner_edges: wgpu::RenderPipeline,
    pub(super) owner_highlight_edges: wgpu::RenderPipeline,
    pub(super) shadow: ShadowPipelines,
    pub(super) mask_shadow: ShadowPipelines,
    pub(super) uniform_layout: wgpu::BindGroupLayout,
    pub(in crate::canvas_wgpu::scene) wind: Option<super::wind::programs::WindPrograms>,
    pub(super) material_layout: wgpu::BindGroupLayout,
    pub(super) lighting_layout: wgpu::BindGroupLayout,
    pub(super) shadow_cascades: bool,
    shadow_raster: Option<shadow_raster::ShadowRasterBindings>,
    pub(super) environment_flavor: EnvironmentPipelineFlavor,
    pub(super) light_placeholder: wgpu::Buffer,
    pub(super) shelter: Option<super::shelter::ShelterGpu>,
    pub(super) cloud_volume: Option<super::cloud_volume::CloudVolume>,
}

#[cfg(test)]
pub(super) use source::{
    shader_source, shader_source_with_shadow_mode as test_cascade_shader_source,
};
mod source;
mod source_coating;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use source::{
    shader_source_with_clearcoat, shader_source_with_material_statistics,
};
pub(in crate::canvas_wgpu::scene) use source::{
    shader_source_with_material_quality, shader_source_with_shadow_mode,
};

impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn surface_sample_count(&self) -> u32 {
        self.scene_msaa.sample_count()
    }
}

#[cfg(test)]
mod sampling_reference;
