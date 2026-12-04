//! 先完整预检，原PBR atlas完成后退九源，再逐层载入明确微高度。
use super::super::{
    atlas, build_terrain_atlas_files, TerrainMaterialAtlasFiles, TerrainMaterialRecipe,
};
use super::{
    budget::{BuildPlan, TerrainMaterialBuildLimits},
    decode, packing, png_output,
};
use image::ImageReader;
use std::path::PathBuf;
use xor_base::{XorError, XorResult};

/// V1必须无height_paths；V2必须三源齐全。源身份/前后SHA由原资产作者事务持有。
pub fn build_terrain_atlas_files_with_heights(
    recipe: &TerrainMaterialRecipe,
    paths: &[[PathBuf; 3]; 3],
    height_paths: Option<&[PathBuf; 3]>,
    limits: TerrainMaterialBuildLimits,
) -> XorResult<TerrainMaterialAtlasFiles> {
    recipe.validate()?;
    match (&recipe.micro_height, height_paths) {
        (None, None) => return build_terrain_atlas_files(recipe, paths),
        (Some(_), Some(_)) => {}
        _ => return Err(error("配方版本与明确三灰度源不匹配")),
    }
    let height_paths = height_paths.expect("上面已检查V2三源");
    let file_limit = limits.max_source_file_bytes.min(64 << 20);
    let mut extents = [[0; 2]; 9];
    for (index, path) in paths.iter().flatten().enumerate() {
        if std::fs::metadata(path).map_err(error)?.len() > file_limit {
            return Err(error("PBR源文件超过64MiB或显式额度"));
        }
        let (w, h) = image::image_dimensions(path).map_err(error)?;
        extents[index] = [w, h];
    }
    let headers = height_paths
        .iter()
        .map(|p| decode::probe(p, file_limit))
        .collect::<XorResult<Vec<_>>>()?;
    let headers: [decode::HeightHeader; 3] = headers.try_into().expect("固定三张灰度源");
    let plan = BuildPlan::new(recipe, &extents, &headers, limits)?;
    // 所有可预见尺寸、来源类型和联合峰值拒绝发生在分配九张PBR图之前。
    let mut images = Vec::with_capacity(9);
    for (index, path) in paths.iter().flatten().enumerate() {
        let mut reader = ImageReader::open(path).map_err(error)?;
        let mut image_limits = image::Limits::default();
        image_limits.max_image_width = Some(4096);
        image_limits.max_image_height = Some(4096);
        image_limits.max_alloc = Some(decode::MAX_DECODER_BYTES);
        reader.limits(image_limits);
        let image = reader.decode().map_err(error)?.to_rgba8();
        if image.dimensions() != (extents[index][0], extents[index][1]) {
            return Err(error("准备期间PBR源尺寸已改变"));
        }
        images.push(image);
    }
    let mut atlas = atlas::build_pbr_atlases(
        recipe,
        std::array::from_fn(|i| std::array::from_fn(|j| &images[i * 3 + j])),
    )?;
    drop(images);
    for layer in 0..3 {
        let image = decode::load(&height_paths[layer], headers[layer], file_limit)?;
        packing::apply_layer(recipe, &mut atlas.arm, layer, image)?;
    }
    Ok(TerrainMaterialAtlasFiles {
        base_color: png_output::encode(atlas.base_color, plan.png_capacity)?,
        normal: png_output::encode(atlas.normal, plan.png_capacity)?,
        arm: png_output::encode(atlas.arm, plan.png_capacity)?,
    })
}
fn error(e: impl std::fmt::Display) -> XorError {
    XorError::message(format!("地表冷构建失败：{e}"))
}
