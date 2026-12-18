//! 天空独立布局仅绑定原Cube/环境参数，不抬高五槽材质Shader的采样门槛。
use crate::canvas_wgpu::initialization::timing::CreationTiming;
use std::num::NonZeroU64;

pub(in crate::canvas_wgpu::scene) fn sky_common() -> String {
    [
        include_str!("../shaders/scene_uniform.wgsl"),
        include_str!("../shaders/hdr_units.wgsl"),
        include_str!("../shaders/cloud_field.wgsl"),
        include_str!("../shaders/moon_analytic.wgsl"),
        include_str!("../shaders/atmosphere.wgsl"),
        include_str!("../shaders/sky.wgsl"),
    ]
    .join("\n")
}

pub(super) fn shader_source() -> String {
    [
        sky_common().as_str(),
        include_str!("../shaders/sky_hdr.wgsl"),
    ]
    .join("\n")
}

impl super::ScenePipelines {
    /// 仅这些配置在视图规划阶段保证非 CAD 矩形不重叠，初始目标 alpha 为零。
    pub(in crate::canvas_wgpu::scene) fn sky_under(
        config: crate::production::ProductionRendererConfig,
    ) -> bool {
        config.screen_ao == crate::production::ScreenAoMode::Ssao
            || config.temporal_aa != crate::production::TemporalAaMode::Disabled
    }
}

pub(super) fn create(
    device: &wgpu::Device,
    uniform: &wgpu::BindGroupLayout,
    legacy: bool,
    main: &wgpu::ShaderModule,
    sample_count: u32,
    under: bool,
    mut timing: Option<&mut CreationTiming>,
) -> (wgpu::RenderPipeline, Option<wgpu::BindGroupLayout>) {
    if legacy {
        let layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "sky_preview_layout",
            || super::bindings::layout(device, "Xor preview sky layout", &[uniform]),
        );
        return (
            CreationTiming::pipeline(timing, "raster_factory", "sky_preview", || {
                super::passes::sky_pipeline(device, main, &layout, sample_count, under)
            }),
            None,
        );
    }
    let environment = CreationTiming::pipeline(
        timing.as_deref_mut(),
        "layout_factory",
        "sky_environment_layout",
        || {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Xor source Cube sky environment layout"),
                entries: &[
                    entry(
                        0,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::Cube,
                            multisampled: false,
                        },
                    ),
                    entry(
                        1,
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    ),
                    entry(
                        2,
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(64),
                        },
                    ),
                ],
            })
        },
    );
    let source = CreationTiming::pipeline(
        timing.as_deref_mut(),
        "cpu_source",
        "sky_hdr_source",
        shader_source,
    );
    let module = CreationTiming::pipeline(
        timing.as_deref_mut(),
        "shader_module_api",
        "sky_hdr_module",
        || {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Xor original HDR Cube background shader"),
                source: wgpu::ShaderSource::Wgsl(
                    super::super::cloud_volume::compose(source, &device.limits()).into(),
                ),
            })
        },
    );
    let layout = CreationTiming::pipeline(
        timing.as_deref_mut(),
        "layout_factory",
        "sky_pipeline_layout",
        || super::bindings::layout(device, "Xor HDR Cube sky layout", &[uniform, &environment]),
    );
    let pipeline = CreationTiming::pipeline(timing, "raster_factory", "sky_hdr", || {
        super::passes::background_pipeline(
            device,
            &module,
            &layout,
            "Xor original HDR Cube sky pipeline",
            "fs_hdr_sky",
            sample_count,
            under,
        )
    });
    (pipeline, Some(environment))
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dedicated_sky_shader_abi12_preserves_original_cube_and_named_offsets() {
        let source = super::shader_source();
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        let ty = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("SceneParams"))
            .unwrap()
            .1;
        let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
            panic!("场景必须是结构体")
        };
        assert_eq!(
            u64::from(*span),
            crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
        );
        for (name, offset) in [
            ("ray_reconstruction_matrix", 512),
            ("fog_color_opacity", 576),
            ("fog_density_height", 592),
            ("fog_distance", 608),
        ] {
            assert_eq!(
                members
                    .iter()
                    .find(|field| field.name.as_deref() == Some(name))
                    .unwrap()
                    .offset,
                offset,
                "{name}"
            );
        }
        let source_texture = module
            .global_variables
            .iter()
            .find(|(_, g)| g.name.as_deref() == Some("sky_source"))
            .unwrap()
            .1;
        assert_eq!(
            source_texture.binding,
            Some(wgpu::naga::ResourceBinding {
                group: 1,
                binding: 0
            })
        );
        assert!(matches!(
            module.types[source_texture.ty].inner,
            wgpu::naga::TypeInner::Image {
                dim: wgpu::naga::ImageDimension::Cube,
                ..
            }
        ));
    }
}
