use xor_math::UVec2;

/// Tile渲染器（移动端优化）
pub struct TileRenderer {
    /// 屏幕分辨率
    pub screen_size: UVec2,
    /// Tile大小
    pub tile_size: UVec2,
    /// Tile网格尺寸
    pub grid_size: UVec2,
    /// Tiles
    pub tiles: Vec<Tile>,
}

/// 单个Tile
#[derive(Debug, Clone)]
pub struct Tile {
    /// Tile索引
    pub index: UVec2,
    /// 屏幕空间位置（左上角）
    pub position: UVec2,
    /// Tile大小
    pub size: UVec2,
    /// 是否需要渲染
    pub needs_render: bool,
    /// 包含的绘制调用数量
    pub draw_call_count: u32,
}

/// 渲染配置
#[derive(Debug, Clone)]
pub struct TileRenderConfig {
    /// 启用Early-Z优化
    pub enable_early_z: bool,
    /// 启用延迟渲染
    pub enable_deferred: bool,
    /// 动态分辨率缩放因子（0.5-1.0）
    pub resolution_scale: f32,
}

impl TileRenderer {
    /// 创建Tile渲染器
    pub fn new(screen_size: UVec2, tile_size: UVec2) -> Self {
        let grid_size = UVec2::new(
            screen_size.x.div_ceil(tile_size.x),
            screen_size.y.div_ceil(tile_size.y),
        );

        let mut tiles = Vec::new();
        for y in 0..grid_size.y {
            for x in 0..grid_size.x {
                let position = UVec2::new(x * tile_size.x, y * tile_size.y);
                let actual_size = UVec2::new(
                    tile_size.x.min(screen_size.x - position.x),
                    tile_size.y.min(screen_size.y - position.y),
                );

                tiles.push(Tile {
                    index: UVec2::new(x, y),
                    position,
                    size: actual_size,
                    needs_render: true,
                    draw_call_count: 0,
                });
            }
        }

        Self {
            screen_size,
            tile_size,
            grid_size,
            tiles,
        }
    }

    /// 获取Tile总数
    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// 获取指定索引的Tile
    pub fn get_tile(&self, index: UVec2) -> Option<&Tile> {
        if index.x < self.grid_size.x && index.y < self.grid_size.y {
            let idx = (index.y * self.grid_size.x + index.x) as usize;
            self.tiles.get(idx)
        } else {
            None
        }
    }

    /// 获取指定索引的Tile（可变）
    pub fn get_tile_mut(&mut self, index: UVec2) -> Option<&mut Tile> {
        if index.x < self.grid_size.x && index.y < self.grid_size.y {
            let idx = (index.y * self.grid_size.x + index.x) as usize;
            self.tiles.get_mut(idx)
        } else {
            None
        }
    }

    /// 标记需要渲染的Tiles
    pub fn mark_dirty_tiles(&mut self, screen_rect: (UVec2, UVec2)) {
        let (min, max) = screen_rect;

        let tile_min = UVec2::new(min.x / self.tile_size.x, min.y / self.tile_size.y);
        let tile_max = UVec2::new(
            max.x.div_ceil(self.tile_size.x),
            max.y.div_ceil(self.tile_size.y),
        );

        for y in tile_min.y..tile_max.y.min(self.grid_size.y) {
            for x in tile_min.x..tile_max.x.min(self.grid_size.x) {
                if let Some(tile) = self.get_tile_mut(UVec2::new(x, y)) {
                    tile.needs_render = true;
                }
            }
        }
    }

    /// 清除所有Tile的渲染标记
    pub fn clear_dirty_flags(&mut self) {
        for tile in &mut self.tiles {
            tile.needs_render = false;
        }
    }

    /// 获取需要渲染的Tiles
    pub fn get_dirty_tiles(&self) -> Vec<&Tile> {
        self.tiles.iter().filter(|t| t.needs_render).collect()
    }

    /// 计算需要渲染的Tile数量
    pub fn dirty_tile_count(&self) -> usize {
        self.tiles.iter().filter(|t| t.needs_render).count()
    }

    /// 更新Tile的绘制调用数量
    pub fn update_draw_calls(&mut self, index: UVec2, count: u32) {
        if let Some(tile) = self.get_tile_mut(index) {
            tile.draw_call_count = count;
        }
    }

    /// 计算总绘制调用数量
    pub fn total_draw_calls(&self) -> u32 {
        self.tiles.iter().map(|t| t.draw_call_count).sum()
    }
}

impl Default for TileRenderConfig {
    fn default() -> Self {
        Self {
            enable_early_z: true,
            enable_deferred: false,
            resolution_scale: 1.0,
        }
    }
}

impl TileRenderConfig {
    /// 创建低功耗配置
    pub fn low_power() -> Self {
        Self {
            enable_early_z: true,
            enable_deferred: true,
            resolution_scale: 0.75,
        }
    }

    /// 创建高质量配置
    pub fn high_quality() -> Self {
        Self {
            enable_early_z: true,
            enable_deferred: false,
            resolution_scale: 1.0,
        }
    }

    /// 应用动态分辨率缩放
    pub fn apply_resolution_scale(&self, size: UVec2) -> UVec2 {
        UVec2::new(
            (size.x as f32 * self.resolution_scale) as u32,
            (size.y as f32 * self.resolution_scale) as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_renderer_creation() {
        let renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        assert_eq!(renderer.screen_size, UVec2::new(1920, 1080));
        assert_eq!(renderer.tile_size, UVec2::new(64, 64));
        assert_eq!(renderer.grid_size, UVec2::new(30, 17));
        assert_eq!(renderer.tile_count(), 30 * 17);
    }

    #[test]
    fn test_get_tile() {
        let renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        let tile = renderer.get_tile(UVec2::new(0, 0));
        assert!(tile.is_some());
        assert_eq!(tile.unwrap().index, UVec2::new(0, 0));
        assert_eq!(tile.unwrap().position, UVec2::new(0, 0));
    }

    #[test]
    fn test_get_tile_out_of_bounds() {
        let renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        let tile = renderer.get_tile(UVec2::new(100, 100));
        assert!(tile.is_none());
    }

    #[test]
    fn test_mark_dirty_tiles() {
        let mut renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        renderer.clear_dirty_flags();

        // 标记屏幕中心区域
        renderer.mark_dirty_tiles((UVec2::new(960, 540), UVec2::new(1024, 604)));

        let dirty_count = renderer.dirty_tile_count();
        assert!(dirty_count > 0);
    }

    #[test]
    fn test_clear_dirty_flags() {
        let mut renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        renderer.clear_dirty_flags();
        assert_eq!(renderer.dirty_tile_count(), 0);
    }

    #[test]
    fn test_get_dirty_tiles() {
        let mut renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        renderer.clear_dirty_flags();
        renderer.mark_dirty_tiles((UVec2::new(0, 0), UVec2::new(128, 128)));

        let dirty_tiles = renderer.get_dirty_tiles();
        assert!(!dirty_tiles.is_empty());
    }

    #[test]
    fn test_update_draw_calls() {
        let mut renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        renderer.update_draw_calls(UVec2::new(0, 0), 10);

        let tile = renderer.get_tile(UVec2::new(0, 0)).unwrap();
        assert_eq!(tile.draw_call_count, 10);
    }

    #[test]
    fn test_total_draw_calls() {
        let mut renderer = TileRenderer::new(UVec2::new(1920, 1080), UVec2::new(64, 64));
        renderer.update_draw_calls(UVec2::new(0, 0), 5);
        renderer.update_draw_calls(UVec2::new(1, 0), 3);

        assert_eq!(renderer.total_draw_calls(), 8);
    }

    #[test]
    fn test_config_default() {
        let config = TileRenderConfig::default();
        assert!(config.enable_early_z);
        assert!(!config.enable_deferred);
        assert_eq!(config.resolution_scale, 1.0);
    }

    #[test]
    fn test_config_low_power() {
        let config = TileRenderConfig::low_power();
        assert!(config.enable_early_z);
        assert!(config.enable_deferred);
        assert_eq!(config.resolution_scale, 0.75);
    }

    #[test]
    fn test_config_high_quality() {
        let config = TileRenderConfig::high_quality();
        assert!(config.enable_early_z);
        assert!(!config.enable_deferred);
        assert_eq!(config.resolution_scale, 1.0);
    }

    #[test]
    fn test_apply_resolution_scale() {
        let config = TileRenderConfig::low_power();
        let scaled = config.apply_resolution_scale(UVec2::new(1920, 1080));
        assert_eq!(scaled, UVec2::new(1440, 810));
    }
}
