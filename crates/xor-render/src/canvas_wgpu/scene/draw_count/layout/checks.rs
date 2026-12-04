//! 描述、绑定、动态对齐和64线程分派必须在资源创建/Scope/Copy之前通过。
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn pipeline(limits: &wgpu::Limits) -> Result<(), CanvasRenderError> {
    for (name, required, actual) in [
        (
            "GPU DrawCount Storage槽",
            6_u32,
            limits.max_storage_buffers_per_shader_stage,
        ),
        (
            "GPU DrawCount Uniform槽",
            2,
            limits.max_uniform_buffers_per_shader_stage,
        ),
        (
            "GPU DrawCount动态Uniform槽",
            2,
            limits.max_dynamic_uniform_buffers_per_pipeline_layout,
        ),
        (
            "GPU DrawCount组内绑定槽",
            8,
            limits.max_bindings_per_bind_group,
        ),
        ("GPU DrawCount绑定组数量", 1, limits.max_bind_groups),
        (
            "GPU DrawCount workgroup线程",
            64,
            limits.max_compute_invocations_per_workgroup,
        ),
        (
            "GPU DrawCount workgroup X",
            64,
            limits.max_compute_workgroup_size_x,
        ),
        (
            "GPU DrawCount workgroup共享空间",
            256,
            limits.max_compute_workgroup_storage_size,
        ),
    ] {
        check(name, u64::from(required), u64::from(actual))?;
    }
    check(
        "GPU DrawCount参数Uniform绑定",
        112,
        limits.max_uniform_buffer_binding_size,
    )?;
    check(
        "GPU DrawCount层选择Uniform绑定",
        16,
        limits.max_uniform_buffer_binding_size,
    )?;
    Ok(())
}

pub(super) fn stride(limits: &wgpu::Limits, bytes: u64) -> Result<u64, CanvasRenderError> {
    let alignment = u64::from(limits.min_uniform_buffer_offset_alignment).max(1);
    if !alignment.is_power_of_two() {
        return Err(invalid("DrawCount Uniform动态对齐必须是2的幂"));
    }
    let alignment = alignment.max(4);
    mul(bytes.div_ceil(alignment), alignment)
}

pub(super) fn mul(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_mul(right).ok_or_else(overflow)
}

pub(super) fn add(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_add(right).ok_or_else(overflow)
}

pub(super) fn check(
    resource: &'static str,
    required_bytes: u64,
    max_bytes: u64,
) -> Result<(), CanvasRenderError> {
    if required_bytes > max_bytes {
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes,
            max_bytes,
        })
    } else {
        Ok(())
    }
}

pub(super) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_draw_count_layout".to_owned(),
        reason,
    }
}

pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "GPU DrawCount容量算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}
