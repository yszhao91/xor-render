//! 原fs_surface的唯一PSO描述；按实际mask创建，不能复用fs_scene的不同附件合同。
use super::{build::RasterBuild, target};
use crate::canvas_wgpu::scene::pipeline;
impl RasterBuild<'_> {
    pub(super) fn variants(
        &self,
        device: &wgpu::Device,
        visible: bool,
        mask: u8,
        coverage: bool,
        filter: bool,
    ) -> [Option<wgpu::RenderPipeline>; 4] {
        assert_eq!(mask & !0b1111, 0, "AOV光栅掩码只允许原四槽");
        let pipelines = self.pipelines;
        let outputs = self.outputs;
        let dynamic = self.dynamic;
        let temporal_aa = self.temporal_aa;
        let shader = &self.shader;
        let wind_layout = &self.wind_layout;
        let control_layout = &self.control_layout;
        let specialized_layout = &self.specialized_layout;
        let identity_layout = &self.identity_layout;
        let compact = filter && pipelines.split.as_ref().is_some_and(|p| p.compact_wind);
        let replay = pipelines.split.as_ref().and_then(|p| p.replay.as_ref());
        let key = coverage && replay.is_some();
        let clustered = filter && replay.is_some();
        let motion_layout = if key {
            replay.map(|k| &k.span)
        } else if filter && !compact {
            pipelines.split.as_ref().unwrap().wind_inputs.as_ref()
        } else {
            self.motion_layout.as_ref()
        };
        let draw_layout =
            visible.then(|| crate::canvas_wgpu::scene::visibility::raster::draw_layout(device));
        let mut layouts = vec![
            Some(wind_layout.as_ref().unwrap_or(&pipelines.uniform_layout)),
            Some(
                control_layout
                    .as_ref()
                    .or(specialized_layout.as_ref())
                    .unwrap_or(&pipelines.material_layout),
            ),
            Some(motion_layout.unwrap_or(identity_layout.as_ref())),
        ];
        if let Some(draw) = &draw_layout {
            layouts.push(Some(draw));
        }
        let split = crate::canvas_wgpu::scene::split_light::active(pipelines, outputs, temporal_aa);
        if split {
            layouts.resize(4, None);
            layouts.push(Some(&pipelines.split.as_ref().unwrap().lighting));
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor shared screen surface pipeline layout"),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
        let mut buffers = pipeline::passes::vertex_buffers(device);
        // 纯位置入口只在 storage 实例设备上构建。保持旧步幅以兼容未分配专用索引的页。
        let positions = coverage && pipelines.split.as_ref().is_some_and(|p| p.position_depth);
        if positions {
            let mut layout = pipeline::passes::position_layout();
            if !pipelines.split.as_ref().is_some_and(|p| p.packed) {
                layout.array_stride = buffers[0].array_stride;
            }
            buffers.truncate(1);
            buffers[0] = layout;
        }
        if dynamic && !positions {
            buffers.push(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 14,
                }],
            });
        }
        let identity_attributes = [wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32,
            offset: 0,
            shader_location: if dynamic { 15 } else { 14 },
        }];
        if outputs.object_id && !pipelines.storage_instances {
            buffers.push(wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &identity_attributes,
            });
        }
        if clustered {
            let spans = replay.is_some_and(|k| k.emit.is_some());
            buffers.push(wgpu::VertexBufferLayout {
                array_stride: if spans { 8 } else { 16 },
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: if spans {
                    &[wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32x2,
                        offset: 0,
                        shader_location: 6,
                    }]
                } else {
                    &[wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 8,
                        shader_location: 6,
                    }]
                },
            });
        }
        let mut targets = vec![outputs
            .normal_roughness
            .then(|| target(wgpu::TextureFormat::Rgba16Float))];
        if outputs.object_id || outputs.motion_vectors {
            targets.push(outputs.object_id.then(|| {
                target(
                    if crate::canvas_wgpu::scene::split_light::direct_history(
                        pipelines,
                        outputs,
                        temporal_aa,
                    ) && crate::canvas_wgpu::scene::split_light::kernel::selected().id
                    {
                        wgpu::TextureFormat::R32Uint
                    } else {
                        wgpu::TextureFormat::Rg16Uint
                    },
                )
            }));
        }
        if outputs.motion_vectors {
            targets.push(Some(target(wgpu::TextureFormat::Rgba16Float)));
        }
        if temporal_aa {
            targets.push(Some(target(wgpu::TextureFormat::R32Float)));
        }
        if crate::canvas_wgpu::scene::surface_memo::active(pipelines, outputs, temporal_aa) {
            targets.extend((0..3).map(|_| {
                let mut t = target(wgpu::TextureFormat::Rgba32Float);
                if !self.writes_memo {
                    t.write_mask = wgpu::ColorWrites::empty();
                }
                Some(t)
            }));
        }
        if split {
            // 透射层最后覆盖 AOV，不得覆盖水下不透明物的光照、深度和可见标记。
            let count = if pipelines.split.as_ref().is_some_and(|p| p.deferred) {
                4
            } else {
                2
            };
            targets.extend((0..count).map(|_| {
                let mut t = target(wgpu::TextureFormat::Rgba32Float);
                #[cfg(debug_assertions)]
                if count == 4 && super::cost::masked(device) {
                    t.write_mask = wgpu::ColorWrites::empty();
                }
                if self.preserve_background {
                    t.write_mask = wgpu::ColorWrites::empty();
                }
                Some(t)
            }));
        }
        if !outputs.normal_roughness && !outputs.object_id && !outputs.motion_vectors {
            targets.clear();
        }
        // 身份写入独立通道。原深度预写仍与表面共用通道且禁止写颜色。
        if coverage && pipelines.split.as_ref().is_some_and(|p| p.wind_ids) {
            targets = vec![Some(target(wgpu::TextureFormat::Rg32Uint))];
        } else if coverage {
            for target in targets.iter_mut().flatten() {
                target.write_mask = wgpu::ColorWrites::empty();
            }
        }
        let vertex = if clustered {
            "vs_replay"
        } else if key {
            if visible {
                "vs_key_visible"
            } else {
                "vs_key"
            }
        } else {
            match (positions, visible) {
                (true, true) => "vs_position_visible",
                (true, false) => "vs_position",
                (false, true) => "vs_surface_visible",
                (false, false) => "vs_surface",
            }
        };
        let fragment = if key {
            "fs_key"
        } else if coverage {
            "fs_wind_depth"
        } else if compact {
            "fs_wind_material"
        } else if filter {
            "fs_wind_winner"
        } else {
            "fs_surface"
        };
        std::array::from_fn(|index| {
            (mask & (1 << index) != 0).then(|| {
                #[cfg(test)]
                let observation=crate::canvas_wgpu::scene::program_preparation::test_observation::begin_api(
                    "pipeline",None,||serde_json::json!({"consumer":"AOVFactory",
                        "shader":crate::canvas_wgpu::scene::program_preparation::test_observation::shader(shader),
                        "raster":index,"requested_mask":mask,"visible":visible,"dynamic":dynamic,"taa":temporal_aa,
                        "vertex_entry":vertex,
                        "fragment_entry":fragment,"samples":pipelines.surface_sample_count(),
                        "targets":format!("{targets:?}")}));
                let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Xor shared screen surface raster variant"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: shader,
                        entry_point: Some(vertex),
                        compilation_options: Default::default(),
                        buffers: &buffers,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: shader,
                        entry_point: Some(fragment),
                        compilation_options: Default::default(),
                        targets: &targets,
                    }),
                    primitive: pipeline::raster::primitive(index & 2 != 0, index & 1 != 0),
                    depth_stencil: Some({
                        // 只读严格相等的预写深度。透明裁切、作者和蒙皮回退仍用原比较及写入。
                        let mut state=pipeline::passes::camera_depth_state(true);
                        if compact && crate::canvas_wgpu::scene::split_light::kernel::selected().visible {
                            state.depth_compare=Some(wgpu::CompareFunction::Equal);
                            state.depth_write_enabled=Some(false);
                        }
                        state
                    }),
                    multisample: wgpu::MultisampleState {
                        count: pipelines.surface_sample_count(),
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                });
                #[cfg(test)]
                crate::canvas_wgpu::scene::program_preparation::test_observation::finish(observation,true,||serde_json::Value::Null);
                pipeline
            })
        })
    }
}
