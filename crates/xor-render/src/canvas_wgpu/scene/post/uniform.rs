//! 固定Post slab纯容量门禁；原target账本在任何实际分配前统一准入。
use super::{PostProcessor, params::uniform_stride};
use crate::canvas_wgpu::CanvasRenderError;

impl PostProcessor {
    pub(in crate::canvas_wgpu::scene) fn uniform_capacity_bytes(&self) -> u64 {
        self.uniform.size()
    }

    pub(in crate::canvas_wgpu::scene) fn uniform_capacity(
        limits: &wgpu::Limits,
    ) -> Result<u64, CanvasRenderError> {
        let alignment = limits.min_uniform_buffer_offset_alignment;
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "设备Post动态Uniform对齐必须为非零二次幂",
            });
        }
        let stride = u64::from(uniform_stride(limits.min_uniform_buffer_offset_alignment));
        let capacity = stride
            .checked_mul(super::super::MAX_VIEWPORTS as u64)
            .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "Post逐view Uniform容量",
                required_bytes: u64::MAX,
                max_bytes: limits.max_buffer_size,
            })?;
        for (resource, required, available) in [
            ("Post逐view Uniform容量", capacity, limits.max_buffer_size),
            (
                "Post64B绑定范围",
                64,
                limits.max_uniform_buffer_binding_size,
            ),
            (
                "Post逐view动态offset",
                capacity - stride,
                u64::from(u32::MAX),
            ),
            (
                "Post动态Uniform绑定数",
                1,
                u64::from(limits.max_dynamic_uniform_buffers_per_pipeline_layout),
            ),
            (
                "Post Uniform stage绑定数",
                1,
                u64::from(limits.max_uniform_buffers_per_shader_stage),
            ),
        ] {
            if required > available {
                return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                    resource,
                    required_bytes: required,
                    max_bytes: available,
                });
            }
        }
        Ok(capacity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_actual_slab_checks_device_size_binding_and_last_offset() {
        let limits = wgpu::Limits::default();
        let bytes = PostProcessor::uniform_capacity(&limits).unwrap();
        assert_eq!(bytes, 16 * 256);
        assert!(
            PostProcessor::uniform_capacity(&wgpu::Limits {
                max_buffer_size: bytes - 1,
                ..limits.clone()
            })
            .is_err()
        );
        for alignment in [0, 3, 63] {
            assert!(
                PostProcessor::uniform_capacity(&wgpu::Limits {
                    min_uniform_buffer_offset_alignment: alignment,
                    ..limits.clone()
                })
                .is_err()
            );
        }
        assert!(
            PostProcessor::uniform_capacity(&wgpu::Limits {
                max_uniform_buffer_binding_size: 63,
                ..limits.clone()
            })
            .is_err()
        );
        assert!(
            PostProcessor::uniform_capacity(&wgpu::Limits {
                min_uniform_buffer_offset_alignment: 1 << 29,
                max_buffer_size: u64::MAX,
                ..limits
            })
            .is_err()
        );
    }
}
