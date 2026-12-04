//! 本帧纯准入→不可变参数提交；取消下一帧重新生成HZB，不读历史深度。
use super::super::occlusion::{OcclusionFramePlan, OcclusionProducer};
use super::{
    OcclusionQueryBinding, OcclusionQueryPrograms,
    bindings::{self},
    params::QueryParams,
};
use crate::canvas_wgpu::{
    CanvasRenderError, resource_budget::ResourceLease, views::FrameViewsPlan,
};
use crate::production::{OcclusionQueryGraphLayout, OcclusionQueryGraphUniform};
use std::sync::Arc;
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct OcclusionConsumerState {
    pub(in crate::canvas_wgpu::scene) program: Option<Arc<OcclusionQueryPrograms>>,
    pub(super) current: Option<ConsumerFrame>,
    active: bool,
    recorded_views: std::cell::Cell<u32>,
    pub(in crate::canvas_wgpu::scene) unsupported_reason: Option<&'static str>,
}
pub(super) struct ConsumerFrame {
    rows: [QueryParams; 16],
    layout: Arc<OcclusionQueryGraphLayout>,
    bindings: [Option<OcclusionQueryBinding>; 16],
}
pub(in crate::canvas_wgpu::scene) struct OcclusionConsumerPlan {
    rows: [QueryParams; 16],
    lease: Option<ResourceLease>,
    stride: u64,
    pub(in crate::canvas_wgpu::scene) graph: Arc<OcclusionQueryGraphLayout>,
    pub(in crate::canvas_wgpu::scene) unsupported_reason: Option<&'static str>,
    pipeline_count: u32,
}
impl OcclusionConsumerPlan {
    pub(in crate::canvas_wgpu::scene) fn needed_pipelines(&self) -> u32 {
        self.pipeline_count
    }
}
impl OcclusionConsumerState {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_retained_resources(
        &self,
        slot: u32,
    ) -> Option<(wgpu::Buffer, [ResourceLease; 4])> {
        self.current
            .as_ref()?
            .bindings
            .get(slot as usize)?
            .as_ref()
            .map(OcclusionQueryBinding::test_resources)
    }
    pub(in crate::canvas_wgpu::scene) fn mark_encoded(&self, slot: u32) {
        self.recorded_views
            .set(self.recorded_views.get() | (1u32 << slot));
    }
    pub(in crate::canvas_wgpu::scene) fn recorded_views(&self) -> u32 {
        self.recorded_views.get().count_ones()
    }
    pub(in crate::canvas_wgpu::scene) fn current_uniform_bytes(&self) -> u64 {
        self.current
            .as_ref()
            .and_then(|f| f.layout.uniform())
            .map_or(0, |u| u.logical_bytes)
    }
    pub(in crate::canvas_wgpu::scene) fn binding(
        &self,
        slot: u32,
    ) -> Option<&OcclusionQueryBinding> {
        self.active
            .then_some(self.current.as_ref()?)
            .and_then(|f| f.bindings.get(slot as usize)?.as_ref())
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "独立借用同帧 producer/计划/view 与三个准入事实，避免复制资源所有者"
    )]
    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        device: &wgpu::Device,
        producer: &OcclusionProducer,
        producer_plan: &OcclusionFramePlan,
        views: &FrameViewsPlan,
        requested: bool,
        available: bool,
        samples: u32,
    ) -> Result<OcclusionConsumerPlan, CanvasRenderError> {
        let limits = device.limits();
        let mut sources = producer.planned_query_views(producer_plan);
        sources.retain(|source| {
            views.views().iter().any(|v| {
                v.output_slot == source.output_slot
                    && v.profile != crate::canvas::RenderCanvasProfile::Cad
            })
        });
        let enabled = requested && available;
        let reason = if requested && !available && !views.views().is_empty() {
            Some("M2需要实际M1 producer及GPU可见性，保持原保守路径")
        } else if enabled && samples != 1 {
            Some("M2的M1中心样本不证明MSAA覆盖，保持原GPU可见性")
        } else if enabled
            && !matches!(
                device.adapter_info().backend,
                wgpu::Backend::Vulkan | wgpu::Backend::Dx12 | wgpu::Backend::Metal
            )
        {
            Some("M2未知Raster后端保持原GPU可见性，不查询HZB")
        } else if enabled
            && (limits.max_uniform_buffers_per_shader_stage < 3
                || limits.max_sampled_textures_per_shader_stage < 1
                || limits.max_bind_groups < 2
                || limits.max_uniform_buffer_binding_size < 96)
        {
            Some("M2原Count两Uniform加独立query Uniform/Texture能力未获准")
        } else {
            None
        };
        if !enabled || reason.is_some() || sources.is_empty() {
            return Ok(OcclusionConsumerPlan {
                rows: [QueryParams::default(); 16],
                lease: None,
                stride: 0,
                graph: Arc::default(),
                unsupported_reason: reason,
                pipeline_count: 0,
            });
        }
        let stride = 96u64.div_ceil(u64::from(limits.min_uniform_buffer_offset_alignment).max(16))
            * u64::from(limits.min_uniform_buffer_offset_alignment).max(16);
        let mut rows = [QueryParams::default(); 16];
        for source in &sources {
            let view = *views
                .views()
                .iter()
                .find(|v| v.output_slot == source.output_slot)
                .expect("同权威view目录");
            rows[source.output_slot as usize] =
                QueryParams::new(view, source.source.extent, source.source.mip_count);
        }
        let pipeline_count = if self.program.is_some() {
            0
        } else {
            OcclusionQueryPrograms::required_count(device)
        };
        if let Some(current) = &self.current {
            if current.layout.views() == sources.as_slice()
                && bytemuck::cast_slice::<QueryParams, u8>(&current.rows)
                    == bytemuck::cast_slice::<QueryParams, u8>(&rows)
            {
                return Ok(OcclusionConsumerPlan {
                    rows,
                    lease: None,
                    stride,
                    graph: current.layout.clone(),
                    unsupported_reason: None,
                    pipeline_count,
                });
            }
        }
        let bytes = stride
            .checked_mul(16)
            .filter(|n| *n <= limits.max_buffer_size)
            .ok_or(CanvasRenderError::OcclusionResourceCapacityOverflow)?;
        let mut reservation = producer.query_budget().reserve(bytes).map_err(|error| {
            super::super::occlusion_frame::error::map(
                super::super::occlusion::OcclusionProducerError::Budget {
                    requested_bytes: bytes,
                    error,
                },
            )
        })?;
        let lease = reservation
            .lease(bytes)
            .map_err(|_| CanvasRenderError::OcclusionResourceCapacityOverflow)?;
        let graph = OcclusionQueryGraphLayout::new(
            sources,
            OcclusionQueryGraphUniform {
                allocation_id: lease.id(),
                logical_bytes: bytes,
                stride,
            },
        )
        .map_err(|_| CanvasRenderError::InvalidSceneOcclusion {
            reason: "M2同版source/Uniform图目录无效",
        })?;
        Ok(OcclusionConsumerPlan {
            rows,
            lease: Some(lease),
            stride,
            graph: Arc::new(graph),
            unsupported_reason: None,
            pipeline_count,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        producer: &OcclusionProducer,
        plan: OcclusionConsumerPlan,
    ) {
        self.recorded_views.set(0);
        self.active = plan.graph.enabled();
        self.unsupported_reason = plan.unsupported_reason;
        if !self.active || plan.lease.is_none() {
            return;
        }
        let program = self.program.as_ref().expect("联合Scope前真实M2程序已准入");
        let uniform =
            bindings::create_uniform(device, &plan.rows, plan.stride, plan.lease.unwrap());
        let mut bindings = std::array::from_fn(|_| None);
        for source in plan.graph.views() {
            let snapshot = producer
                .query_snapshot(source.output_slot)
                .expect("M2不得借旧/别viewHZB");
            assert_eq!(snapshot.leases[1].id(), source.source.allocation_id);
            bindings[source.output_slot as usize] = Some(OcclusionQueryBinding::new(
                device,
                &program.layout,
                snapshot,
                uniform.clone(),
                source.output_slot,
            ));
        }
        self.current = Some(ConsumerFrame {
            rows: plan.rows,
            layout: plan.graph,
            bindings,
        });
    }
}
