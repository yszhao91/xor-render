//! 程序候选只描述缺项；Root统一预算及Validation scope后才创建实际PSO。
use super::super::ScenePipelines;
use super::{programs::*, SurfaceOutputState};
use crate::{canvas::CanvasAuxiliaryOutputs, canvas_wgpu::CanvasRenderError};
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct SurfaceProgramStage {
    outputs: CanvasAuxiliaryOutputs,
    native_lines: bool,
    native_program: Option<super::native::NativeLineProgram>,
    temporal_aa: bool,
    producer: Option<Arc<SurfaceProducerProgram>>,
    resolve: Option<Arc<ResolveProgram>>,
    identity_layout: Option<Arc<wgpu::BindGroupLayout>>,
    count: u32,
    author: Option<super::author::SurfaceAuthorDescriptor>,
    author_capacity: Option<super::super::material_programs::ProgramCapacityLease>,
}
pub(in crate::canvas_wgpu) struct PreparedSurfaceProgram {
    native_program: Option<super::native::NativeLineProgram>,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
    producer: Arc<SurfaceProducerProgram>,
    resolve: Arc<ResolveProgram>,
}

impl SurfaceOutputState {
    pub(in crate::canvas_wgpu) fn stage_programs_author(
        &self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
        outputs: CanvasAuxiliaryOutputs,
        temporal_aa: bool,
        demand: &super::super::material_programs::AuthorSceneDemand,
        native_lines: bool,
    ) -> Result<Option<SurfaceProgramStage>, CanvasRenderError> {
        super::native::validate_outputs(native_lines, outputs, temporal_aa)?;
        if outputs.is_empty()
            || self.programs[resolve_key(outputs, temporal_aa)]
                .as_ref()
                .is_some_and(|p| {
                    p.producer.matches_static_author(demand)
                        && (!native_lines || p.producer.native_lines.is_some())
                })
        {
            return Ok(None);
        }
        super::motion_limits::validate(device, pipelines, outputs)?;
        super::temporal_limits::validate(&device.limits(), outputs, temporal_aa)?;
        let limits = device.limits();
        if outputs.object_id {
            if limits.max_bindings_per_bind_group < 10 {
                return Err(CanvasRenderError::UnsupportedSceneVertexLayout {
                    limit: "max_bindings_per_bind_group",
                    required: 10,
                    available: limits.max_bindings_per_bind_group as u64,
                });
            }
            if pipelines.storage_instances {
                let required = 5 + u32::from(pipelines.visible.is_some());
                if limits.max_storage_buffers_per_shader_stage < required {
                    return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                        resource: "共享对象身份VS Storage绑定数",
                        required_bytes: required as u64,
                        max_bytes: limits.max_storage_buffers_per_shader_stage as u64,
                    });
                }
            } else if limits.max_vertex_attributes < 15 || limits.max_vertex_buffers < 3 {
                let (limit, required, available) = if limits.max_vertex_attributes < 15 {
                    ("max_vertex_attributes", 15, limits.max_vertex_attributes)
                } else {
                    ("max_vertex_buffers", 3, limits.max_vertex_buffers)
                };
                return Err(CanvasRenderError::UnsupportedSceneVertexLayout {
                    limit,
                    required,
                    available: available as u64,
                });
            }
        }
        let resolve = self.resolves[resolve_key(outputs, temporal_aa)].clone();
        let producer = self.author_producers[producer_key(outputs, temporal_aa)]
            .as_ref()
            .filter(|p| p.matches_static_author(demand))
            .or_else(|| {
                self.producers[producer_key(outputs, temporal_aa)]
                    .as_ref()
                    .filter(|p| p.matches_static_author(demand))
            })
            .cloned();
        let previous = self.author_producers[producer_key(outputs, temporal_aa)]
            .as_ref()
            .or(self.producers[producer_key(outputs, temporal_aa)].as_ref())
            .cloned();
        // 已命中的producer可供新resolve/native-line复用；不能再遍历/克隆作者变体表。
        let author = if producer.is_none() {
            super::author::SurfaceAuthorDescriptor::from_demand(
                demand,
                pipelines,
                outputs,
                temporal_aa,
                false,
                previous.clone(),
            )?
        } else {
            None
        };
        if let Some(author) = &author {
            for source in author.specialized.values() {
                if source.controlled {
                    pipelines
                        .validate_controlled_main_layer_limits(&limits, source.family as usize)?;
                } else {
                    pipelines.validate_author_main_layer_limits(
                        &limits,
                        0,
                        source.family as usize,
                    )?;
                }
            }
        }
        let variants = 4 + u32::from(pipelines.visible.is_some()) * 4;
        let count = u32::from(producer.is_none() && previous.is_none()) * variants
            + author.as_ref().map_or(0, |a| a.multiplier())
                * (1 + u32::from(pipelines.visible.is_some()))
            + u32::from(resolve.is_none())
            + u32::from(
                native_lines && self.native_line_programs[usize::from(outputs.object_id)].is_none(),
            );
        // 保留原生PSO实际创建时的layout身份；作者程序替换不能换掉其绑定布局。
        let identity_layout = self.native_line_programs[usize::from(outputs.object_id)]
            .as_ref()
            .map(|p| p.identity_layout.clone())
            .or_else(|| {
                self.producers
                    .iter()
                    .chain(&self.author_producers)
                    .flatten()
                    .find(|p| p.outputs.object_id == outputs.object_id)
                    .map(|p| p.identity_layout.clone())
            });
        Ok(Some(SurfaceProgramStage {
            outputs,
            native_lines,
            native_program: self.native_line_programs[usize::from(outputs.object_id)].clone(),
            temporal_aa,
            producer,
            resolve,
            identity_layout,
            count,
            author,
            author_capacity: None,
        }))
    }

    pub(in crate::canvas_wgpu) fn publish(&mut self, prepared: PreparedSurfaceProgram) {
        let index = resolve_key(prepared.outputs, prepared.temporal_aa);
        if let Some(native) = prepared.native_program {
            self.native_line_programs[usize::from(prepared.outputs.object_id)] = Some(native);
        }
        let key = producer_key(prepared.outputs, prepared.temporal_aa);
        if prepared.producer.has_author() {
            if self.producers[key].is_none() {
                self.producers[key] = Some(prepared.producer.builtin());
            }
            self.author_producers[key] = Some(prepared.producer.clone());
        } else {
            self.author_producers[key] = None;
            self.producers[key] = Some(prepared.producer.clone());
        }
        self.resolves[index] = Some(prepared.resolve.clone());
        self.programs[index] = Some(SurfaceOutputProgram {
            producer: prepared.producer,
            resolve: prepared.resolve,
        });
    }
}
impl SurfaceProgramStage {
    pub(in crate::canvas_wgpu::scene) fn author_pipeline_count(&self, p: &ScenePipelines) -> u32 {
        self.author.as_ref().map_or(0, |a| a.multiplier()) * (1 + u32::from(p.visible.is_some()))
    }
    pub(in crate::canvas_wgpu::scene) fn with_author_capacity(
        mut self,
        c: Option<super::super::material_programs::ProgramCapacityLease>,
    ) -> Self {
        self.author_capacity = c;
        self
    }
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        self.count
    }
    /// 只能由同设备checked preparation调用；此函数不自行发布缓存。
    pub(in crate::canvas_wgpu) fn prepare(
        self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
    ) -> Result<PreparedSurfaceProgram, CanvasRenderError> {
        let mut producer = match self.producer {
            Some(producer) => producer,
            None => Arc::new(super::control::create_pair(
                device,
                pipelines,
                super::control::PairRequest {
                    outputs: self.outputs,
                    temporal_aa: self.temporal_aa,
                    identity_layout: self.identity_layout,
                    normal: self.author,
                    capacity: self.author_capacity,
                },
            )?),
        };
        let native_program = if self.native_lines {
            let native = self.native_program.unwrap_or_else(|| {
                super::native::create(device, pipelines, self.outputs, &producer.identity_layout)
            });
            let mut next = (*producer).clone();
            next.native_lines = Some(native.pipeline.clone());
            producer = Arc::new(next);
            Some(native)
        } else {
            None
        };
        let resolve = self.resolve.unwrap_or_else(|| {
            Arc::new(super::resolve::create(
                device,
                self.outputs,
                pipelines.surface_sample_count(),
                self.temporal_aa,
                super::super::split_light::direct_history(
                    pipelines,
                    self.outputs,
                    self.temporal_aa,
                ),
            ))
        });
        Ok(PreparedSurfaceProgram {
            native_program,
            outputs: self.outputs,
            temporal_aa: self.temporal_aa,
            producer,
            resolve,
        })
    }
}
