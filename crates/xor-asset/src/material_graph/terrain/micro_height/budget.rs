//! 分阶段逻辑容量准入；公式对应当前image0.25.5缓冲，不称物理RSS上限。
use super::super::TerrainMaterialRecipe;
use super::decode::{HeightHeader, MAX_DECODER_BYTES};
use xor_base::{XorError, XorResult};

/// V2只允许降低原硬门；不能通过调用参数把九源256MiB改成无限额度。
#[derive(Debug, Clone, Copy)]
pub struct TerrainMaterialBuildLimits {
    pub max_decoded_source_bytes: u64,
    pub max_working_bytes: u64,
    pub max_source_file_bytes: u64,
}
impl Default for TerrainMaterialBuildLimits {
    fn default() -> Self {
        Self {
            max_decoded_source_bytes: 256 << 20,
            max_working_bytes: 1 << 30,
            max_source_file_bytes: 64 << 20,
        }
    }
}
pub(super) struct BuildPlan {
    #[cfg(test)]
    pub source_bytes: u64,
    #[cfg(test)]
    pub working_bytes: u64,
    pub png_capacity: u64,
}
impl BuildPlan {
    pub fn new(
        recipe: &TerrainMaterialRecipe,
        pbr: &[[u32; 2]; 9],
        heights: &[HeightHeader; 3],
        limits: TerrainMaterialBuildLimits,
    ) -> XorResult<Self> {
        recipe.validate()?;
        let interior = u64::from(recipe.tile_size - 2 * recipe.gutter);
        let interior_pixels = mul(interior, interior)?;
        let atlas_one = mul(
            mul(u64::from(recipe.tile_size), u64::from(recipe.tile_size))?,
            16,
        )?;
        let atlas = mul(atlas_one, 3)?;
        let mut source_bytes = 0;
        let mut pbr_peak = 0;
        let mut decode_peak = 0;
        for extent in pbr {
            let n = pixels(*extent)?;
            source_bytes = add(source_bytes, mul(n, 4)?)?;
            // RGBA32F等原像素与RGBA8转换共存也预付；内部解码工作额另计。
            decode_peak = decode_peak.max(mul(n, 20)?);
            // linear原图16N、纵向RGBA32F(16*width*interior)、横向16I²、最终RGBA8 4I²。
            let resize = add(mul(n, 16)?, mul(mul(u64::from(extent[0]), interior)?, 16)?)?;
            pbr_peak = pbr_peak.max(add(resize, mul(interior_pixels, 20)?)?);
        }
        let pbr_bytes = source_bytes;
        let mut height_peak = 0;
        for header in heights {
            if !matches!(header.bits, 8 | 16) {
                return Err(error("灰度准备计划只允许原8/16bit样本"));
            }
            let n = pixels(header.extent)?;
            source_bytes = add(source_bytes, mul(n, u64::from(header.bits / 8))?)?;
            // 解码原样本≤2N与normalized float4N共存；再按一次灰度resize原实现计缓冲。
            let resize = add(
                mul(n, 6)?,
                mul(mul(u64::from(header.extent[0]), interior)?, 16)?,
            )?;
            height_peak = height_peak.max(add(resize, mul(interior_pixels, 4)?)?);
        }
        if source_bytes > limits.max_decoded_source_bytes.min(256 << 20) {
            return Err(error("九PBR与三灰度源联合解码容量超过256MiB或显式额度"));
        }
        // FilterType::Triangle权重向量按最多4096元素预付，原BufReader和控制数据计64KiB。
        let control = (4096 * 4 + 65536) as u64;
        let pbr_work = add(add(pbr_bytes, atlas)?, pbr_peak)?;
        let decode_work = add(add(pbr_bytes, decode_peak)?, MAX_DECODER_BYTES)?;
        let height_work = add(add(atlas, height_peak)?, MAX_DECODER_BYTES)?;
        // 限额Write精确拒绝PNG溢出；三PNG逐一编码，保守包含全部atlas与三个输出上限。
        let png_capacity = add(mul(atlas_one, 2)?, 65536)?;
        let encode_work = add(add(atlas, mul(png_capacity, 3)?)?, MAX_DECODER_BYTES)?;
        let working_bytes = add(
            pbr_work.max(decode_work).max(height_work).max(encode_work),
            control,
        )?;
        if working_bytes > limits.max_working_bytes.min(1 << 30) {
            return Err(error("V2 atlas冷构建联合工作容量超过1GiB或显式额度"));
        }
        Ok(Self {
            #[cfg(test)]
            source_bytes,
            #[cfg(test)]
            working_bytes,
            png_capacity,
        })
    }
}
fn pixels(extent: [u32; 2]) -> XorResult<u64> {
    if extent.iter().any(|n| *n == 0 || *n > 4096) {
        return Err(error("源尺寸必须为1..4096"));
    }
    mul(u64::from(extent[0]), u64::from(extent[1]))
}
fn add(a: u64, b: u64) -> XorResult<u64> {
    a.checked_add(b).ok_or_else(|| error("容量算术溢出"))
}
fn mul(a: u64, b: u64) -> XorResult<u64> {
    a.checked_mul(b).ok_or_else(|| error("容量算术溢出"))
}
fn error(s: &str) -> XorError {
    XorError::message(s)
}
