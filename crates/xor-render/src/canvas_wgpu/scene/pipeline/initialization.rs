//! 场景管线的轻量装配；GPU能力已在构造前冻结。
use super::bindings::{layout, material_layout, material_layout_with_statistics, uniform_layout};
use super::lighting_layout::lighting_layout;
use super::passes::{background_pipeline, edge_pipeline};
use super::raster::{ShadowPipelines, SurfacePipelines};
use super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::canvas_wgpu::initialization::timing::CreationTiming;
use crate::production::ProductionRendererConfig;
mod seed;
use seed::Seed;

impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        config: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
        timing: &mut CreationTiming,
    ) -> Self {
        let statistics =
            config.specular_aa == crate::production::SpecularAaMode::GeometricAndTexture;
        let source =
            CreationTiming::pipeline(Some(&mut *timing), "cpu_source", "main_source", || {
                super::source::shader_source_with_material_quality(
                    super::super::instance_binding::storage_instances(device),
                    flavor != EnvironmentPipelineFlavor::LegacyModes,
                    config.uses_shadow_cascades(),
                    config.specular_aa,
                )
            });
        let material_layout = CreationTiming::pipeline(
            Some(&mut *timing),
            "layout_factory",
            "material_layout",
            || {
                if statistics {
                    material_layout_with_statistics(device, true)
                } else {
                    material_layout(device)
                }
            },
        );
        Self::assemble(
            device,
            config,
            flavor,
            source,
            material_layout,
            Some(timing),
        )
    }

    /// 生产与受控reference共用同一PSO/draw装配，只改变材质采样源和布局。
    pub(super) fn assemble(
        device: &wgpu::Device,
        config: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
        source: String,
        material_layout: wgpu::BindGroupLayout,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let Seed {
            cascades,
            shadow_raster,
            scene_sample_count,
            legacy,
            shader,
            final_source,
            uniform_layout,
            lighting_layout,
            cad_background_layout,
        } = Seed::new(device, config, flavor, source, timing.as_deref_mut());
        let (sky, sky_environment_layout) = super::sky::create(
            device,
            &uniform_layout,
            legacy,
            &shader,
            scene_sample_count,
            Self::sky_under(config),
            timing.as_deref_mut(),
        );
        let scene_layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "scene_layout",
            || {
                layout(
                    device,
                    "Xor production scene layout",
                    &[&uniform_layout, &material_layout, &lighting_layout],
                )
            },
        );
        let shadow_pipeline_layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "shadow_pipeline_layout",
            || {
                super::shadow_raster::pipeline_layout(
                    device,
                    &uniform_layout,
                    None,
                    shadow_raster.as_ref(),
                )
            },
        );
        let mask_shadow_layout = CreationTiming::pipeline(
            timing.as_deref_mut(),
            "layout_factory",
            "mask_shadow_layout",
            || {
                super::shadow_raster::pipeline_layout(
                    device,
                    &uniform_layout,
                    Some(&material_layout),
                    shadow_raster.as_ref(),
                )
            },
        );
        let visible =
            (config.gpu_visibility && super::super::visibility::supported(device)).then(|| {
                super::super::visibility::VisiblePipelines::new(
                    device,
                    &shader,
                    [&uniform_layout, &material_layout, &lighting_layout],
                    legacy,
                    scene_sample_count,
                    timing.as_deref_mut(),
                )
            });
        CreationTiming::pipeline_branches(
            timing.as_deref_mut(),
            legacy,
            visible.is_some(),
            cascades,
        );
        Self {
            scene_msaa: config.scene_msaa,
            shadow_reset: super::super::shadow_pass::reset_pipeline(device),
            shader_target: None,
            cloud_volume: None,
            shelter: None,
            light_placeholder: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Xor uniform local-light fallback placeholder"),
                size: 64,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            visible,
            storage_instances: super::super::instance_binding::storage_instances(device),
            split: super::super::split_light::Program::new(
                device,
                config,
                flavor,
                &uniform_layout,
                &final_source,
            ),
            surface_memo: config.screen_ao == crate::production::ScreenAoMode::Ssao
                && super::super::surface_memo::supported(&device.limits()),
            material_quality: config.specular_aa,
            sky,
            sky_environment_layout,
            moon: None,
            cad_background: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "cad_background",
                || {
                    background_pipeline(
                        device,
                        &shader,
                        &cad_background_layout,
                        "Xor CAD neutral background pipeline",
                        "fs_cad_background",
                        scene_sample_count,
                        false,
                    )
                },
            ),
            // 与pipeline/3分支一致：Direct首次真实需求在原M1同批创建。
            surface: SurfacePipelines::empty(legacy),
            builtin_source: final_source
                .replace("\r\n", "\n")
                .contains(&include_str!("../shaders/tangent_space.wgsl").replace("\r\n", "\n"))
                .then(|| final_source.clone()),
            contours: super::contours::ContourPrograms::new(
                legacy,
                device.limits().max_inter_stage_shader_variables >= 11,
                final_source,
            ),
            transparent: None,
            precipitation: None,
            precipitation_coverage: None,
            coating: None,
            specular: [None, None],
            glass: std::array::from_fn(|_| None),
            main_layers: std::array::from_fn(|_| None),
            author_programs: Default::default(),
            wind: None,
            authored_lines: None,
            feedback_face: None,
            edges: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "direct_edges",
                || {
                    edge_pipeline(
                        device,
                        &shader,
                        &scene_layout,
                        "Xor production geometry edge pipeline",
                        "fs_edge",
                        false,
                        scene_sample_count,
                    )
                },
            ),
            highlight_edges: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "direct_highlight",
                || {
                    edge_pipeline(
                        device,
                        &shader,
                        &scene_layout,
                        "Xor production interaction outline pipeline",
                        "fs_highlight_edge",
                        false,
                        scene_sample_count,
                    )
                },
            ),
            owner_edges: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "owner_depth_edges",
                || {
                    edge_pipeline(
                        device,
                        &shader,
                        &scene_layout,
                        "Xor planar owner-depth geometry edges",
                        "fs_edge_owner",
                        false,
                        scene_sample_count,
                    )
                },
            ),
            owner_highlight_edges: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "owner_depth_highlight",
                || {
                    edge_pipeline(
                        device,
                        &shader,
                        &scene_layout,
                        "Xor planar owner-depth interaction edges",
                        "fs_highlight_edge_owner",
                        false,
                        scene_sample_count,
                    )
                },
            ),
            shadow: CreationTiming::pipeline(
                timing.as_deref_mut(),
                "raster_factory",
                "opaque_shadow",
                || {
                    ShadowPipelines::new(
                        device,
                        &shader,
                        &shadow_pipeline_layout,
                        config.shadow_depth_bias,
                        false,
                        cascades,
                    )
                },
            ),
            mask_shadow: CreationTiming::pipeline(timing, "raster_factory", "mask_shadow", || {
                ShadowPipelines::new(
                    device,
                    &shader,
                    &mask_shadow_layout,
                    config.shadow_depth_bias,
                    true,
                    cascades,
                )
            }),
            shadow_depth_bias: config.shadow_depth_bias,
            uniform_layout,
            material_layout,
            lighting_layout,
            shadow_cascades: cascades,
            shadow_raster,
            environment_flavor: flavor,
            shader,
            scene_layout,
        }
    }
}
