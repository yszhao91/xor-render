//! Compute/动态Motion仅依据已请求Device限额；所有owner沿原两账本，不增额度。
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
};
pub(in crate::canvas_wgpu::scene) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_skinning".into(),
        reason,
    }
}
pub(super) fn bytes(l: &wgpu::Limits, count: u64, stride: u64) -> Result<u64, CanvasRenderError> {
    let bytes = count
        .checked_mul(stride)
        .ok_or_else(|| invalid("蒙皮容量乘法溢出"))?
        .max(4);
    if bytes > l.max_buffer_size || bytes > l.max_storage_buffer_binding_size {
        return Err(invalid("蒙皮实际Storage容量超出获准Device"));
    }
    Ok(bytes)
}
pub(super) fn dispatch(l: &wgpu::Limits, count: u32) -> Result<[u32; 2], CanvasRenderError> {
    let groups = count.div_ceil(64);
    let max = l.max_compute_workgroups_per_dimension;
    if max == 0 {
        return Err(invalid("蒙皮缺少计算dispatch能力"));
    }
    let x = groups.min(max).max(1);
    let y = groups.div_ceil(x);
    if y > max {
        return Err(invalid("蒙皮完整顶点超出二维dispatch能力"));
    }
    Ok([x, y])
}
pub(in crate::canvas_wgpu::scene) fn validate(
    l: &wgpu::Limits,
    motion: bool,
    storage: bool,
    id: bool,
) -> Result<(), CanvasRenderError> {
    if l.max_compute_invocations_per_workgroup < 64
        || l.max_compute_workgroup_size_x < 64
        || l.max_storage_buffers_per_shader_stage < 6
        || l.max_uniform_buffers_per_shader_stage < 1
        || l.max_uniform_buffer_binding_size < 16
        || l.max_bind_groups < 1
        || l.max_bindings_per_bind_group < 7
    {
        return Err(invalid("实际蒙皮需要64线程、6Storage与16B Uniform"));
    }
    if motion {
        let attrs = 15 + u32::from(!storage && id);
        let buffers = if storage { 2 } else { 3 + u32::from(id) };
        if l.max_vertex_attributes < attrs || l.max_vertex_buffers < buffers {
            return Err(invalid("动态Motion前位置与整数ID顶点流超出获准Device"));
        }
    }
    Ok(())
}
pub(super) fn lease(
    budget: &ResourceBudget,
    bytes: u64,
) -> Result<ResourceLease, CanvasRenderError> {
    budget
        .reserve(bytes)
        .map_err(|e| super::super::materials::budget_error(e, bytes))?
        .lease(bytes)
        .map_err(|_| invalid("蒙皮分配凭证失败"))
}
