//! 实际Caster绘制只查询已准入槽；绑定和间接参数仍由原Shadow路径提供。
use super::*;
use crate::canvas_wgpu::{
    scene::{mesh::SceneBatch, SceneRenderer},
    uploads::FrameUploads,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn author_mask_shadow_pipeline(
        &self,
        batch: &SceneBatch,
        visible: bool,
        local: bool,
        mirrored: bool,
        uploads: &mut FrameUploads<'_>,
    ) -> Option<&wgpu::RenderPipeline> {
        if batch.material.surface.mask_coverage != xor_asset::MaterialMaskCoverage::HardCutoff {
            return None;
        }
        let program = batch.material_key.program_digest()?;
        let author = &self.pipelines.author_programs;
        if !author.mask_programs.contains(&program) {
            return None;
        }
        let key = ShadowKey {
            program,
            local,
            visible,
            wind: batch.wind_recipe.is_some(),
            raster: if batch.double_sided {
                2
            } else {
                u8::from(mirrored)
            },
        };
        let family = author
            .shadow_variants
            .get(&key)
            .expect("作者Mask Shadow实际路由须先联合准入");
        uploads.retain_author_program(family.owner.clone());
        Some(&family.pipeline)
    }
}
