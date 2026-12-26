//! 同一Scene/target账本全活准入；旧snapshot/BG/在途Copy最后owner消失才退款。
use super::abi::{CAPTURE_BYTES, SOURCE_BYTES, VIEW_BYTES};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct TemporalLayout {
    pub sources: u32,
    pub source_bytes: u64,
    pub view_stride: u64,
    pub view_bytes: u64,
    pub dispatch: [u32; 2],
}
/// Capture的Compute五表与Surface的Vertex绑定分别计限，不能跨stage求和。
/// 完整motion Vertex需求由原Surface准入验证；此处保留本域实际捕获/输入条件。
pub(super) fn validate_capture_limits(
    limits: &wgpu::Limits,
    storage: bool,
    vertex_storage: bool,
) -> Result<(), CanvasRenderError> {
    if !vertex_storage {
        return Err(unsupported(
            "刚体运动输出需要同Context实际授权的Vertex Storage能力",
        ));
    }
    let required = if storage { 5 } else { 2 };
    if limits.max_storage_buffers_per_shader_stage < required
        || limits.max_uniform_buffers_per_shader_stage < 2
        || limits.max_dynamic_uniform_buffers_per_pipeline_layout < 2
    {
        return Err(unsupported(
            "运动捕获/输入Storage和逐view Uniform不满足实际Device限制",
        ));
    }
    if storage
        && (limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64)
    {
        return Err(unsupported("当前Storage运动捕获需要64线程Compute工作组"));
    }
    Ok(())
}
impl TemporalLayout {
    pub(super) fn new(
        limits: &wgpu::Limits,
        sources: u64,
        storage: bool,
    ) -> Result<Self, CanvasRenderError> {
        let sources = u32::try_from(sources).map_err(|_| overflow())?;
        let source_bytes = u64::from(sources.max(1))
            .checked_mul(SOURCE_BYTES)
            .ok_or_else(overflow)?;
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(unsupported("运动Uniform对齐必须为非零二次幂"));
        }
        let view_stride = VIEW_BYTES
            .div_ceil(alignment)
            .checked_mul(alignment)
            .ok_or_else(overflow)?;
        let view_bytes = view_stride.checked_mul(16).ok_or_else(overflow)?;
        for (label, bytes, maximum) in [
            (
                "不可变运动来源144B",
                source_bytes,
                limits
                    .max_buffer_size
                    .min(limits.max_storage_buffer_binding_size),
            ),
            ("运动逐view Uniform", view_bytes, limits.max_buffer_size),
            (
                "运动单view Uniform绑定",
                VIEW_BYTES,
                limits.max_uniform_buffer_binding_size,
            ),
        ] {
            if bytes > maximum {
                return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                    resource: label,
                    required_bytes: bytes,
                    max_bytes: maximum,
                });
            }
        }
        if view_stride * 15 > u64::from(u32::MAX) {
            return Err(overflow());
        }
        if !storage {
            return Ok(Self {
                sources,
                source_bytes,
                view_stride,
                view_bytes,
                dispatch: [0, 0],
            });
        }
        if limits.max_compute_workgroups_per_dimension == 0 {
            return Err(overflow());
        }
        let groups = u64::from(sources).div_ceil(64);
        let x = groups
            .min(u64::from(limits.max_compute_workgroups_per_dimension))
            .max(1);
        let y = groups.div_ceil(x).max(1);
        if y > u64::from(limits.max_compute_workgroups_per_dimension) {
            return Err(overflow());
        }
        Ok(Self {
            sources,
            source_bytes,
            view_stride,
            view_bytes,
            dispatch: [x as u32, y as u32],
        })
    }
}

pub(super) struct TemporalLeases {
    pub candidate: ResourceLease,
    pub input: ResourceLease,
    pub uniform: ResourceLease,
    pub capture: Option<ResourceLease>,
}
impl TemporalLeases {
    pub(super) fn admit(
        layout: TemporalLayout,
        scene: &ResourceBudget,
        target: &ResourceBudget,
        pool: &mut crate::canvas_wgpu::scene::targets::AttachmentPool,
        storage: bool,
    ) -> Result<Self, CanvasRenderError> {
        let scene_bytes = layout.source_bytes.checked_mul(2).ok_or_else(overflow)?;
        let target_bytes = layout
            .view_bytes
            .checked_add(if storage { CAPTURE_BYTES } else { 0 })
            .ok_or_else(overflow)?;
        let mut scene = scene
            .reserve(scene_bytes)
            .map_err(|e| budget_error(e, scene_bytes, "场景表与运动来源"))?;
        let mut target = pool
            .reserve(target, target_bytes)
            .map_err(|e| budget_error(e, target_bytes, "附件与运动Uniform"))?;
        Ok(Self {
            candidate: scene.lease(layout.source_bytes).map_err(|_| overflow())?,
            input: scene.lease(layout.source_bytes).map_err(|_| overflow())?,
            uniform: target.lease(layout.view_bytes).map_err(|_| overflow())?,
            capture: storage
                .then(|| target.lease(CAPTURE_BYTES))
                .transpose()
                .map_err(|_| overflow())?,
        })
    }
}
fn budget_error(
    error: ResourceBudgetError,
    bytes: u64,
    resource: &'static str,
) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource,
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        _ => overflow(),
    }
}
pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::FrameTargetCapacityOverflow
}
pub(super) fn unsupported(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::UnsupportedCanvasOutput { reason }
}
