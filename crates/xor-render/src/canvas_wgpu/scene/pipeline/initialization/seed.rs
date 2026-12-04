//! 原Shader与初始布局按原调用/计时顺序机械抽出，不持新的共享所有者。
use super::*;

pub(super) struct Seed {
    pub(super) cascades: bool,
    pub(super) shadow_raster: Option<super::super::shadow_raster::ShadowRasterBindings>,
    pub(super) scene_sample_count: u32,
    pub(super) legacy: bool,
    pub(super) shader: wgpu::ShaderModule,
    pub(super) final_source: std::sync::Arc<str>,
    pub(super) uniform_layout: wgpu::BindGroupLayout,
    pub(super) lighting_layout: wgpu::BindGroupLayout,
    pub(super) cad_background_layout: wgpu::PipelineLayout,
}

impl Seed {
    pub(super) fn new(
        device: &wgpu::Device,
        config: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
        source: String,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let cascades = config.uses_shadow_cascades();
        let shadow_raster = cascades.then(|| {
            CreationTiming::pipeline(
                timing.as_deref_mut(),
                "layout_factory",
                "shadow_raster_bindings",
                || super::super::shadow_raster::ShadowRasterBindings::new(device),
            )
        });
        let scene_sample_count = config.scene_msaa.sample_count();
        let legacy = flavor == EnvironmentPipelineFlavor::LegacyModes;
        let source = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "cpu_source",
            "main_fog_coverage_source",
            || {
                super::super::sampled_pbr::source(
                    device,
                    &crate::canvas_wgpu::scene::fog::source::finalize(&source),
                    config.scene_msaa,
                )
            },
        );
        let final_source: std::sync::Arc<str> = source.into();
        let shader = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "shader_module_api",
            "main_module",
            || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor production PBR shader"),
                    source: wgpu::ShaderSource::Wgsl(final_source.as_ref().into()),
                })
            },
        );
        let uniform_layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "uniform_layout",
            || uniform_layout(device),
        );
        let lighting_layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "lighting_layout",
            || lighting_layout(device, flavor, cascades),
        );
        let cad_background_layout =
            CreationTiming::pipeline(timing, "layout_factory", "cad_background_layout", || {
                layout(
                    device,
                    "Xor production CAD background layout",
                    &[&uniform_layout],
                )
            });
        Self {
            cascades,
            shadow_raster,
            scene_sample_count,
            legacy,
            shader,
            final_source,
            uniform_layout,
            lighting_layout,
            cad_background_layout,
        }
    }
}
