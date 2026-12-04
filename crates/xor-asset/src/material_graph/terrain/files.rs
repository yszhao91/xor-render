//! 原作者资源冷解码/编码入口，先约束全部源图联合容量再分配。
use super::{build_terrain_atlases, TerrainMaterialRecipe};
use image::{ImageEncoder, ImageReader};
use std::path::PathBuf;
use xor_base::{XorError, XorResult};
/// 对原作者文件流式取摘要；证明与生成前后同源，避免持有第二份解码像素。
pub fn terrain_source_digest(path: &std::path::Path) -> XorResult<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| XorError::message(e.to_string()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| XorError::message(e.to_string()))?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hash.finalize().iter().map(|v| format!("{v:02x}")).collect())
}
/// 编码为三个普通PNG作者源，由原资产工作流承担角色Cook与GPU发布。
pub struct TerrainMaterialAtlasFiles {
    pub base_color: Vec<u8>,
    pub normal: Vec<u8>,
    pub arm: Vec<u8>,
}
pub fn build_terrain_atlas_files(
    recipe: &TerrainMaterialRecipe,
    paths: &[[PathBuf; 3]; 3],
) -> XorResult<TerrainMaterialAtlasFiles> {
    recipe.validate()?;
    let error = |e: String| XorError::message(format!("地表源解码失败：{e}"));
    let mut bytes = 0u64;
    for path in paths.iter().flatten() {
        let (w, h) = image::image_dimensions(path).map_err(|e| error(e.to_string()))?;
        bytes = bytes
            .checked_add(u64::from(w) * u64::from(h) * 4)
            .ok_or_else(|| error("容量溢出".into()))?;
        if w == 0 || h == 0 || w > 4096 || h > 4096 || bytes > 256 << 20 {
            return Err(error("九源解码联合容量超过256MiB或单图超过4096".into()));
        }
    }
    let images = paths
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|path| {
                    ImageReader::open(path)
                        .map_err(|e| error(e.to_string()))?
                        .decode()
                        .map(|i| i.to_rgba8())
                        .map_err(|e| error(e.to_string()))
                })
                .collect::<XorResult<Vec<_>>>()
        })
        .collect::<XorResult<Vec<_>>>()?;
    let atlas = build_terrain_atlases(
        recipe,
        std::array::from_fn(|i| std::array::from_fn(|j| &images[i][j])),
    )?;
    let encode = |image: image::RgbaImage| -> XorResult<Vec<u8>> {
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| error(e.to_string()))?;
        Ok(bytes)
    };
    Ok(TerrainMaterialAtlasFiles {
        base_color: encode(atlas.base_color)?,
        normal: encode(atlas.normal)?,
        arm: encode(atlas.arm)?,
    })
}
