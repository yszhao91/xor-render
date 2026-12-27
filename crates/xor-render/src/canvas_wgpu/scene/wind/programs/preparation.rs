//! 只有原联合ProgramBudget/checkedscope之后创建；均复用真实位置/Mask入口。
use super::*;
use crate::canvas_wgpu::scene::{pipeline, visibility::raster::draw_layout};
use std::num::NonZeroU64;
impl WindProgramStage {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> WindPrograms {
        let layout = p
            .wind_uniform_layout()
            .cloned()
            .unwrap_or_else(|| pipeline::bindings::uniform_layout_with_wind(device, true));
        let wind_source = |raw| {
            let mut src = super::super::shader::compose(raw);
            if self.packed {
                debug_assert!(p.storage_instances);
                src.push_str(include_str!("../shadow_position.wgsl"));
            }
            src
        };
        let source = wind_source(pipeline::shader_source_with_material_quality(
            p.storage_instances,
            p.environment_flavor
                != crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor::LegacyModes,
            p.shadow_cascades,
            p.material_quality,
        ));
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor wind shared actual geometry utility"),
            source: wgpu::ShaderSource::Wgsl(
                crate::canvas_wgpu::scene::pipeline::sampled_pbr::source(
                    device,
                    &source,
                    p.scene_msaa,
                )
                .into(),
            ),
        });
        let create_shadow = |visible: bool, local: bool| {
            let local_raster = local.then(|| {
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Xor wind same local shadow80"),
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 7,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: NonZeroU64::new(80),
                        },
                        count: None,
                    }],
                })
            });
            let local_shader = local.then(|| {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor wind point spot same local source"),
                    source: wgpu::ShaderSource::Wgsl(
                        crate::canvas_wgpu::scene::pipeline::finalize_surface_source(
                            device,
                            &(wind_source(
                                crate::canvas_wgpu::scene::local_shadows::shader::source(
                                    p.storage_instances,
                                    p.material_quality,
                                ),
                            )),
                        )
                        .into(),
                    ),
                })
            });
            let draw = visible.then(|| draw_layout(device));
            let mut packed = None;
            let regular = std::array::from_fn(|index| {
                let raster = local_raster.as_ref().or_else(|| p.shadow_raster_layout());
                let mut groups = vec![
                    Some(&layout),
                    (index == 1).then_some(&p.material_layout),
                    raster,
                ];
                if let Some(draw) = &draw {
                    groups.push(Some(draw));
                }
                let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor wind opaque mask caster layout"),
                    bind_group_layouts: &groups,
                    immediate_size: 0,
                });
                if self.packed && index == 0 {
                    packed = Some(ShadowPipelines::packed(
                        device,
                        local_shader.as_ref().unwrap_or(&shader),
                        &pl,
                        p.shadow_depth_bias,
                        visible,
                        !local && p.shadow_cascades,
                    ));
                }
                ShadowPipelines::new_with_visibility(
                    device,
                    local_shader.as_ref().unwrap_or(&shader),
                    &pl,
                    p.shadow_depth_bias,
                    index == 1,
                    visible,
                    !local && p.shadow_cascades,
                )
            });
            WindShadowFamily { regular, packed }
        };
        let create_edges = |visible: bool| {
            let draw = visible.then(|| draw_layout(device));
            let mut groups = vec![
                Some(&layout),
                Some(&p.material_layout),
                Some(&p.lighting_layout),
            ];
            groups.extend(draw.as_ref().map(Some));
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Xor wind actual edge layout"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
            ["fs_edge", "fs_highlight_edge"].map(|entry| {
                pipeline::passes::edge_pipeline(
                    device,
                    &shader,
                    &pl,
                    "Xor wind same edge material",
                    entry,
                    visible,
                    p.surface_sample_count(),
                )
            })
        };
        WindPrograms {
            layout: layout.clone(),
            shadow: self.demand.directional.then(|| create_shadow(false, false)),
            visible_shadow: self
                .demand
                .directional_visible
                .then(|| create_shadow(true, false)),
            local: self.demand.local.then(|| create_shadow(false, true)),
            visible_local: self.demand.local_visible.then(|| create_shadow(true, true)),
            edges: self.demand.edges.then(|| create_edges(false)),
            visible_edges: (self.demand.edges && self.visible).then(|| create_edges(true)),
        }
    }
}
