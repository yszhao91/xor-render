//! 只用真实Device与原MeshLOD限额；不把Adapter较大能力当 acquired。
use crate::canvas_wgpu::CanvasRenderError;
pub(super) fn sizes(limits: &wgpu::Limits, count: usize) -> Result<[u64; 3], CanvasRenderError> {
    let count = u64::try_from(count).map_err(|_| invalid())?;
    if count == 0
        || count > u64::from(u32::MAX) / 16
        || limits.max_storage_buffers_per_shader_stage < 7
        || limits.max_bindings_per_bind_group < 10
        || limits.max_compute_invocations_per_workgroup < 64
        || limits.max_compute_workgroup_size_x < 64
        || limits.max_compute_workgroups_per_dimension == 0
    {
        return Err(invalid());
    }
    let sizes = [
        count.checked_mul(64),
        count.checked_mul(4 * 16),
        count.checked_mul(4 * 16),
    ];
    let maximum = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size);
    let sizes = sizes.map(|v| v.unwrap_or(u64::MAX));
    if sizes.iter().any(|v| *v > maximum) {
        return Err(invalid());
    }
    Ok(sizes)
}
pub(in crate::canvas_wgpu::scene) fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_terrain_gpu".into(),
        reason: "地形真实Storage/Compute/目录容量未获准",
    }
}
