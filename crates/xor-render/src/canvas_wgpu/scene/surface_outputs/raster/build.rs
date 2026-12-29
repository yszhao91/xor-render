//! 一次AOV Shader/资源布局装配；全四槽与作者稀疏槽借用同一个构造结果。
use super::RasterRequest;
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_wgpu::scene::{pipeline, ScenePipelines},
};
use std::{num::NonZeroU64, sync::Arc};

pub(super) struct RasterBuild<'a> {
    pub(super) pipelines: &'a ScenePipelines,
    pub(super) outputs: CanvasAuxiliaryOutputs,
    pub(super) temporal_aa: bool,
    pub(super) dynamic: bool,
    pub(super) writes_memo: bool,
    pub(super) preserve_background: bool,
    pub(super) shader: wgpu::ShaderModule,
    pub(super) wind_layout: Option<wgpu::BindGroupLayout>,
    pub(super) control_layout: Option<wgpu::BindGroupLayout>,
    pub(super) specialized_layout: Option<wgpu::BindGroupLayout>,
    pub(super) identity_layout: Arc<wgpu::BindGroupLayout>,
    pub(super) empty_identity: Option<wgpu::BindGroup>,
    pub(super) motion_layout: Option<wgpu::BindGroupLayout>,
}
impl<'a> RasterBuild<'a> {
    pub(super) fn new(
        device: &wgpu::Device,
        pipelines: &'a ScenePipelines,
        request: RasterRequest<'_>,
    ) -> Result<Self, crate::canvas_wgpu::CanvasRenderError> {
        let RasterRequest {
            outputs,
            temporal_aa,
            identity_layout,
            dynamic,
            wind,
            author,
            controlled,
        } = request;
        let identity_layout = identity_layout.unwrap_or_else(|| {
            Arc::new(
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Xor screen surface source identity layout"),
                    entries: &if outputs.object_id && pipelines.storage_instances {
                        vec![wgpu::BindGroupLayoutEntry {
                            binding: 9,
                            visibility: wgpu::ShaderStages::VERTEX,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: true },
                                has_dynamic_offset: false,
                                min_binding_size: NonZeroU64::new(4),
                            },
                            count: None,
                        }]
                    } else {
                        Vec::new()
                    },
                }),
            )
        });
        let motion_layout = outputs.motion_vectors.then(|| {
            super::super::motion_layout::create(
                device,
                outputs.object_id && pipelines.storage_instances,
            )
        });
        let empty_identity = (!outputs.motion_vectors
            && (!outputs.object_id || !pipelines.storage_instances))
            .then(|| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor screen surface empty source identity"),
                    layout: &identity_layout,
                    entries: &[],
                })
            });
        let source = super::super::shader::source_dynamic_author(
            pipelines,
            outputs,
            temporal_aa,
            dynamic,
            author,
        )?;
        // 无可复用闭包的获胜片元也必须覆写零标签，不能透出后方同深度的材质。
        let writes_memo = source.host().contains("@location(6) memo_key:");
        let source = source.map_host(|source| {
            let source = if wind {
                crate::canvas_wgpu::scene::wind::shader::compose(source)
            } else {
                source
            };
            use crate::canvas_wgpu::scene::split_light;
            let source = if split_light::active(pipelines, outputs, temporal_aa) {
                let complete = author.is_none() || source.contains("// XOR_COMPLETE_TERRAIN");
                let src = split_light::compose(source, pipelines.material_quality, complete);
                if split_light::deferred(pipelines, outputs, temporal_aa) {
                    split_light::visible_producer(
                        src,
                        pipelines.split.as_ref().is_some_and(|p| p.final_receiver),
                        pipelines.split.as_ref().is_some_and(|p| p.late_material),
                    )
                } else {
                    src
                }
            } else {
                source
            };
            let source = if wind
                && author.is_none()
                && super::coverage_enabled(pipelines, outputs, temporal_aa)
            {
                if pipelines
                    .split
                    .as_ref()
                    .is_some_and(|p| p.position_depth && p.replay.is_none())
                {
                    source + include_str!("position.wgsl")
                } else {
                    super::coverage::append(source)
                }
            } else if !wind
                && !dynamic
                && author.is_none()
                && split_light::kernel::selected().visible
                && split_light::direct_history(pipelines, outputs, temporal_aa)
            {
                // 静态地形与原始视图入口共用 scene_position，保留主图层和可见实例目录。
                source
                    + &include_str!("position.wgsl")
                        .replace("wind_current_position(position, model)", "position")
            } else {
                source
            };
            let source = pipeline::finalize_surface_source(device, &source);
            let source = split_light::move_lights(split_light::surface(pipelines, source));
            let source = if wind
                && author.is_none()
                && super::coverage_enabled(pipelines, outputs, temporal_aa)
            {
                let selected = pipelines.split.as_ref().unwrap();
                if let Some(kernel) = &selected.replay {
                    super::replay::link(source, selected.count_wind, kernel.emit.is_some())
                } else if selected.compact_wind {
                    let mut source = super::compact::link(source);
                    if split_light::specialized_wind() || split_light::kernel::selected().foliage {
                        super::compact::specialize(&mut source);
                    }
                    source
                } else if selected.wind_ids {
                    super::visibility::link(source, selected.filter_wind, selected.count_wind)
                } else {
                    source
                }
            } else {
                source
            };
            #[cfg(debug_assertions)]
            let source = super::cost::link(device, source);
            let source = if split_light::direct_history(pipelines, outputs, temporal_aa)
                && split_light::kernel::selected().id
            {
                source
                    .replace("object_id: vec2<u32>", "object_id: u32")
                    .replace(
                        "vec2<u32>(vertex.source_id & 65535u, vertex.source_id >> 16u)",
                        "vertex.source_id",
                    )
            } else {
                source
            };
            let source = super::terrain::weather(source);
            if outputs.motion_vectors && super::super::phase_pages::enabled(device) {
                super::super::phase_pages::link(source)
            } else {
                source
            }
        });
        #[cfg(test)]
        let observation_group =
            crate::canvas_wgpu::scene::program_preparation::test_observation::group(|| {
                serde_json::json!({
                    "consumer":"AOV","program_digest":author.and_then(|a|a.program.as_ref()).map(|p|p.digest()),
                    "native":author.and_then(|a|a.program.as_ref()).is_some_and(|p|p.as_wgsl().is_some()),
                    "storage":pipelines.storage_instances,"wind":wind,"dynamic":dynamic,"taa":temporal_aa,
                    "outputs":outputs.bits(),"resource_family":author.map(|a|a.resource_family),"controlled":controlled
                })
            });
        #[cfg(test)]
        let source = source.with_test_observation(observation_group);
        let shader_source = source.into_gpu(
            author.and_then(|a| a.program.as_deref()),
            pipelines.shader_target,
        )?;
        #[cfg(test)]
        let observation =
            crate::canvas_wgpu::scene::program_preparation::test_observation::begin_api(
                "module",
                observation_group,
                || {
                    serde_json::json!({"consumer":"AOV",
                "program_digest":author.and_then(|a|a.program.as_ref()).map(|p|p.digest())})
                },
            );
        // Dynamic/Wind/覆盖文本已完成，之后只走Core最终IR或同核portable出口。
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor shared screen surface exact wind family"),
            source: shader_source,
        });
        #[cfg(test)]
        crate::canvas_wgpu::scene::program_preparation::test_observation::finish(
            observation,
            true,
            || serde_json::json!({"shader":crate::canvas_wgpu::scene::program_preparation::test_observation::shader(&shader)}),
        );
        let wind_layout = wind.then(|| pipeline::bindings::uniform_layout_with_wind(device, true));
        let control_layout = controlled.then(|| {
            pipeline::main_layers::controlled_material_layout(
                device,
                pipelines.material_quality
                    == crate::production::SpecularAaMode::GeometricAndTexture,
                author.map_or(0, |a| a.resource_family as usize),
            )
        });
        let specialized_layout = author
            .filter(|a| a.resource_family != 0)
            .map(|a| super::super::import_resources::layout(device, pipelines, a.resource_family));
        Ok(Self {
            pipelines,
            outputs,
            temporal_aa,
            dynamic,
            writes_memo,
            preserve_background: author.is_some_and(|a| a.resource_family & 4 != 0),
            shader,
            wind_layout,
            control_layout,
            specialized_layout,
            identity_layout,
            empty_identity,
            motion_layout,
        })
    }
}
