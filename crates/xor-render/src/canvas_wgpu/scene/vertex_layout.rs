//! 用实际Device限制预检当前选定实例路径，PSO创建之前结构化拒绝。
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn validate(limits: &wgpu::Limits, storage: bool) -> Result<(), CanvasRenderError> {
    let attributes = if storage { 5 } else { 14 };
    let buffers = if storage { 1 } else { 2 };
    let stride = if storage {
        std::mem::size_of::<super::mesh::SceneVertex>()
    } else {
        std::mem::size_of::<super::mesh::SceneInstance>()
    } as u64;
    for (limit, required, available) in [
        (
            "max_vertex_attributes",
            attributes,
            u64::from(limits.max_vertex_attributes),
        ),
        (
            "max_vertex_buffers",
            buffers,
            u64::from(limits.max_vertex_buffers),
        ),
        (
            "max_vertex_buffer_array_stride",
            stride,
            u64::from(limits.max_vertex_buffer_array_stride),
        ),
    ] {
        if available < required {
            return Err(CanvasRenderError::UnsupportedSceneVertexLayout {
                limit,
                required,
                available,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_layers_storage_does_not_require_the_fallback_integer_vertex_layout() {
        let limits = wgpu::Limits {
            max_vertex_attributes: 5,
            max_vertex_buffers: 1,
            max_vertex_buffer_array_stride: 72,
            ..Default::default()
        };
        assert!(validate(&limits, true).is_ok());
        assert!(matches!(
            validate(&limits, false),
            Err(CanvasRenderError::UnsupportedSceneVertexLayout {
                limit: "max_vertex_attributes",
                required: 14,
                available: 5
            })
        ));
    }

    #[test]
    fn data_layers_fallback_preflights_integer_attribute_and_full_stride() {
        let mut limits = wgpu::Limits {
            max_vertex_attributes: 14,
            max_vertex_buffers: 2,
            max_vertex_buffer_array_stride: 128,
            ..Default::default()
        };
        assert!(matches!(
            validate(&limits, false),
            Err(CanvasRenderError::UnsupportedSceneVertexLayout {
                limit: "max_vertex_buffer_array_stride",
                required: 144,
                available: 128
            })
        ));
        limits.max_vertex_buffer_array_stride = 144;
        assert!(validate(&limits, false).is_ok());
    }
}
