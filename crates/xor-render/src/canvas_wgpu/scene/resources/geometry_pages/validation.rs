//! 描述容量及页内顶点地址预检；整批失败时不能创建GPU资源。
use super::types::GeometryPageCapacity;
use crate::canvas_wgpu::{scene::mesh::GeometryCpuPage, CanvasRenderError};

pub(super) fn describe(
    limits: &wgpu::Limits,
    page: &GeometryCpuPage,
) -> Result<(GeometryPageCapacity, [u64; 2]), CanvasRenderError> {
    let vertices = u32::try_from(page.vertices.len()).map_err(|_| invalid())?;
    u32::try_from(page.indices.len()).map_err(|_| invalid())?;
    if page.indices.iter().any(|&index| index >= vertices) {
        return Err(invalid());
    }
    if !page.positions.is_empty()
        && (page.positions.len() != page.vertices.len()
            || page.source_vertices.is_some()
            || page.depth_offset == 0)
    {
        return Err(invalid());
    }
    let used = [
        size_of_val(page.vertices.as_slice()) as u64,
        size_of_val(page.indices.as_slice()) as u64 + size_of_val(page.positions.as_slice()) as u64,
    ];
    let capacity = GeometryPageCapacity {
        vertices: used[0].max(4),
        indices: used[1].max(4),
    };
    check_limits(limits, capacity)?;
    Ok((capacity, used))
}

pub(super) fn check_limits(
    limits: &wgpu::Limits,
    capacity: GeometryPageCapacity,
) -> Result<(), CanvasRenderError> {
    for (resource, required_bytes) in [
        ("几何页顶点Buffer", capacity.vertices),
        ("几何页索引Buffer", capacity.indices),
    ] {
        if required_bytes > limits.max_buffer_size {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource,
                required_bytes,
                max_bytes: limits.max_buffer_size,
            });
        }
    }
    Ok(())
}

fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_geometry_pages".to_owned(),
        reason: "几何页元素数或页内顶点地址无效",
    }
}
