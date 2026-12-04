//! wholeBuffer容量与实际对象域/source域同时检查；不以Shader越界护栏代替准入。
use super::super::resources::PlannedSceneCapacityView;
use crate::{canvas_wgpu::CanvasRenderError, production::ProductionRendererConfig};

pub(super) fn config(config: ProductionRendererConfig) -> Result<(), CanvasRenderError> {
    if config.gpu_mesh_lod
        && ((config.gpu_occlusion_producer && !config.gpu_occlusion_culling)
            || !config.mesh_lod_screen_error_pixels.is_finite()
            || config.mesh_lod_screen_error_pixels <= 0.0
            || config.mesh_lod_screen_error_pixels > 1.0e6)
    {
        return Err(invalid(
            "LOD像素误差必须有限且为正；单独M1与LOD互斥；M2只允许已排除多层seed的真实当前帧路线",
        ));
    }
    Ok(())
}

pub(super) fn inputs(
    limits: &wgpu::Limits,
    future: PlannedSceneCapacityView,
    source_count: usize,
) -> Result<(), CanvasRenderError> {
    let [objects, sources, bounds] = future.lod_rows;
    if sources != source_count as u64 || bounds < objects {
        return Err(invalid("LOD未来对象表、来源绘制项与边界行不一致"));
    }
    let limit = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size);
    for (capacity, rows, stride) in [
        (future.transforms, objects, 112),
        (future.references, sources, 16),
        (future.metadata, objects, 32),
        (future.bounds, bounds, 32),
    ] {
        let required = rows
            .checked_mul(stride)
            .ok_or_else(|| invalid("LOD输入表字节算术溢出"))?
            .max(stride);
        if capacity < required || !capacity.is_multiple_of(4) {
            return Err(invalid("LOD实际输入Buffer容量不足或未对齐"));
        }
        if capacity > limit {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "GPU LOD实际输入whole binding",
                required_bytes: capacity,
                max_bytes: limit,
            });
        }
    }
    Ok(())
}

fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_lod_frame".into(),
        reason,
    }
}
