//! 从已获准实际格式借相同payload；Copy和重放仍持实际目标原费用凭证。
use super::super::{MipUploadPlan, Revision};
use crate::{
    canvas_wgpu::uploads::{FrameUploads, TextureBlockLayout},
    production::RenderTextureAsset,
};

pub(super) fn mips(
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut FrameUploads<'_>,
    asset: &RenderTextureAsset,
    revision: Revision,
    target: (
        &wgpu::Texture,
        &crate::canvas_wgpu::resource_budget::ResourceLease,
    ),
    plans: Vec<MipUploadPlan>,
) {
    let block_layout = TextureBlockLayout::for_format(revision.format).expect("已验证上传格式");
    for (level, plan) in plans.into_iter().enumerate() {
        let source_level = revision.first_source_mip as usize + level;
        let data = if revision.derived_payload_digest.is_some() {
            &asset.cooked_bc7.as_ref().expect("实际BC7来源已校验").mips[source_level].blocks[..]
        } else {
            &asset.mips[source_level].rgba8[..]
        };
        debug_assert_eq!(plan.logical_bytes, data.len() as u64);
        debug_assert_eq!(
            plan.padded_bytes,
            u64::from(plan.stride) * u64::from(block_layout.rows(plan.extent))
        );
        debug_assert!(plan.last_row_span <= plan.padded_bytes);
        // Full与固定尾同样使用原Copy journal：每个碎片持真实root租约和完成事实。
        uploads.write_streaming_texture_rows(encoder, target, level as u32, data, plan.extent, 0);
    }
}
