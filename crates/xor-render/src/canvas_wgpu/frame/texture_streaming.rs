//! 候选Copy与所有原上传域联合准入；复用真实映射池检查，不另开额度。
use crate::canvas_wgpu::{
    scene::{SceneRenderer, TextureStreamingFrameBudget},
    uploads::FrameUploads,
    CanvasRenderError,
};
pub(super) fn budget(
    renderer: &SceneRenderer,
    uploads: &FrameUploads<'_>,
    parts: impl IntoIterator<Item = u64>,
    source_changed: bool,
) -> Result<TextureStreamingFrameBudget, CanvasRenderError> {
    let overflow = || CanvasRenderError::UploadBudgetExceeded {
        requested_bytes: u64::MAX,
        reserved_bytes: uploads.reserved(),
        max_bytes: uploads.budget_bytes(),
    };
    let other_required = parts
        .into_iter()
        .try_fold(0_u64, u64::checked_add)
        .ok_or_else(overflow)?;
    let config = renderer.effect_config();
    let replayed_bytes = uploads.pending_material_texture_replay_bytes();
    let available_padded_bytes = config
        .material_texture_streaming
        .max_upload_bytes_per_frame
        .min(uploads.budget_bytes())
        .saturating_sub(replayed_bytes);
    let max_chunk_bytes = uploads.max_chunk_bytes();
    // 原映射池真实幂次块和行对齐由同Reservation检查，最终prepare仍联合完整域。
    let requested_bound = available_padded_bytes
        .checked_add(max_chunk_bytes)
        .and_then(|v| v.checked_add(254))
        .ok_or_else(overflow)?;
    let available_staging_bytes =
        uploads.available_texture_streaming_staging_bytes(other_required, requested_bound);
    Ok(TextureStreamingFrameBudget {
        max_chunk_bytes,
        available_padded_bytes,
        available_staging_bytes,
        replayed_bytes,
        source_changed,
    })
}
