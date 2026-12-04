//! VB/IB分别受同一个实际页上限约束；容量乘法不用CPU usize掩盖u32地址。
use crate::canvas_wgpu::CanvasRenderError;

pub(in crate::canvas_wgpu::scene) struct GeometryPageLayout {
    pub(super) bytes: u64,
    pub(super) vertices: usize,
    pub(super) indices: usize,
}

impl GeometryPageLayout {
    pub(in crate::canvas_wgpu::scene) fn new(bytes: u64) -> Result<Self, CanvasRenderError> {
        if bytes < 4 {
            return Err(capacity("几何页空Buffer", 4, bytes));
        }
        Ok(Self {
            bytes,
            vertices: (bytes / std::mem::size_of::<super::super::SceneVertex>() as u64)
                .min(u64::from(u32::MAX)) as usize,
            indices: (bytes / 4).min(u64::from(u32::MAX)) as usize,
        })
    }
}

pub(super) fn capacity(
    resource: &'static str,
    required_bytes: u64,
    max_bytes: u64,
) -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource,
        required_bytes,
        max_bytes,
    }
}

pub(super) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_geometry_pages".into(),
        reason,
    }
}
