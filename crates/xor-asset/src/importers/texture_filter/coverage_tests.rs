//! 覆盖率独立整数面积、量化粒度、真实PNG入口及严格阶段准入合同。
mod boundaries;
mod filtering;
mod identity;
mod importer;
mod optimality;

use super::{build, FilterPlan};
use crate::{
    TextureAlphaFilter as Alpha, TextureImportSettings, TextureMipBuildLimits,
    TextureMipRecipe as Recipe, TexturePayload,
};

fn recipe(cutoff: f32, factor: f32) -> Recipe {
    Recipe::Color {
        alpha: Alpha::cutoff_coverage(cutoff, factor).unwrap(),
    }
}

fn filtered(size: [u32; 2], pixels: &[[u8; 4]], recipe: Recipe, max_size: u32) -> TexturePayload {
    let settings = TextureImportSettings {
        mip_recipe: recipe,
        srgb: true,
        max_size,
        ..Default::default()
    };
    let bytes = pixels.iter().flatten().copied().collect::<Vec<_>>();
    let plan = FilterPlan::new(
        size,
        bytes.len() as u64,
        &settings,
        TextureMipBuildLimits::default(),
    )
    .unwrap();
    build(bytes, plan, &settings).unwrap()
}

fn passing(bytes: &[u8], cutoff: f32, factor: f32) -> usize {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| (p[3] as f32 / 255.0) * factor >= cutoff)
        .count()
}
