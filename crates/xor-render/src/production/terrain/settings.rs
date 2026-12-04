//! 作者地形设置在冷入口严格验证，休眠字段同样不能sanitize掉错误。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TerrainGridSettings {
    pub chunk_cells: u32,
    pub pixel_error: f32,
}
impl Default for TerrainGridSettings {
    fn default() -> Self {
        Self {
            chunk_cells: 32,
            pixel_error: 2.0,
        }
    }
}
impl TerrainGridSettings {
    pub fn validate(self) -> Result<(), TerrainGridSettingsError> {
        if !matches!(self.chunk_cells, 8 | 16 | 32)
            || !self.pixel_error.is_finite()
            || self.pixel_error <= 0.0
            || self.pixel_error > 64.0
        {
            return Err(TerrainGridSettingsError);
        }
        Ok(())
    }
    pub fn maximum_level(self) -> u32 {
        self.chunk_cells.ilog2()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainGridSettingsError;
impl std::fmt::Display for TerrainGridSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("地形分块必须为8/16/32格，像素误差必须有限且在(0,64]内")
    }
}
impl std::error::Error for TerrainGridSettingsError {}
