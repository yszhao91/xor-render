//! 已规划字段暂存与其他域上界的checked算术；排除FRAME。
use crate::canvas_wgpu::CanvasRenderError;

fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "场景上传暂存算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}

pub(super) fn sum(parts: impl IntoIterator<Item = u64>) -> Result<u64, CanvasRenderError> {
    parts.into_iter().try_fold(0_u64, |sum, bytes| {
        sum.checked_add(bytes).ok_or_else(overflow)
    })
}

pub(super) fn instance_bytes(
    fields: u64,
    materials: usize,
    bounds: usize,
    spatial: u64,
) -> Result<u64, CanvasRenderError> {
    let charge = |count: usize, stride: u64| {
        u64::try_from(count)
            .ok()
            .and_then(|count| count.checked_mul(stride))
            .ok_or_else(overflow)
    };
    sum([
        fields,
        charge(
            materials,
            crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
        )?,
        charge(bounds, 40)?,
        spatial,
    ])
}
