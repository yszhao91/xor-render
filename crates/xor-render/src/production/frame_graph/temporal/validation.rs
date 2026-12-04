//! 所有新增Buffer先以真实票据校验；这里不声称完整RSS或GPU子区间合同。
use super::{TemporalGraphBuffer, TemporalGraphBufferUsage as U};
use crate::production::frame_graph::ProductionGraphError;

pub(super) fn validate(
    storage: bool,
    mask: u32,
    owned: &[TemporalGraphBuffer; 3],
    capture: Option<TemporalGraphBuffer>,
) -> Result<(), ProductionGraphError> {
    let [candidate, input, uniform] = *owned;
    let buffers = owned.iter().copied().chain(capture);
    let invalid = mask == 0
        || mask & !0xffff != 0
        || buffers
            .into_iter()
            .any(|buffer| buffer.allocation_id == 0 || buffer.logical_bytes == 0)
        || candidate.allocation_id == input.allocation_id
        || capture.is_some_and(|params| params.allocation_id == uniform.allocation_id)
        || candidate.logical_bytes % 144 != 0
        || candidate.logical_bytes != input.logical_bytes
        || candidate.usage != U::StorageCopySourceDestination
        || input.usage != U::StorageCopyDestination
        || uniform.usage != U::UniformCopyDestination
        || uniform.logical_bytes < 128 * 16
        || uniform.logical_bytes % (16 * 16) != 0
        || storage != capture.is_some()
        || capture.is_some_and(|buffer| {
            buffer.logical_bytes != 16 || buffer.usage != U::UniformCopyDestination
        });
    if invalid {
        Err(ProductionGraphError::InvalidGraph(
            "Temporal票据身份、容量、用途或有效view资格无效".into(),
        ))
    } else {
        Ok(())
    }
}
