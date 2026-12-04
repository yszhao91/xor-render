//! 实际格式选择之后借同一作者或派生mip；没有每层payload副本和重复哈希。
use super::*;
pub(in crate::canvas_wgpu::scene::textures::cache) fn upload_mips(
    asset: &RenderTextureAsset,
    revision: Revision,
    limits: &wgpu::Limits,
    max_chunk: u64,
) -> Result<Vec<MipUploadPlan>, CanvasRenderError> {
    let plan = |physical_level: usize, len: u64| {
        MipUploadPlan::new_with_format(
            revision.extent,
            physical_level as u32,
            len,
            limits,
            max_chunk,
            revision.format,
        )
    };
    if revision.derived_payload_digest.is_some() {
        asset
            .cooked_bc7
            .as_ref()
            .expect("冷验证已保留配对派生链")
            .mips[revision.first_source_mip as usize..]
            .iter()
            .enumerate()
            .map(|(level, mip)| plan(level, mip.blocks.len() as u64))
            .collect()
    } else {
        asset.mips[revision.first_source_mip as usize..]
            .iter()
            .enumerate()
            .map(|(level, mip)| plan(level, mip.rgba8.len() as u64))
            .collect()
    }
}
