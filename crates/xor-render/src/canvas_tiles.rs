//! 层次瓦片接入既有世界渲染入口；源数据、资源驻留与像素绘制各归原 Owner。
use crate::canvas_scene::CanvasSceneObject;
use crate::canvas_world::CanvasWorldSceneSnapshot;
use xor_terrain_streaming::hierarchy::{TileHierarchy, TileSelection, TileSelectionBudget};

/// 资源 Owner 交付的一块完整 Ready 内容，包含其所有 primitive 和材质依赖。
/// 缺失/正在加载的块不要加入此列表；不是拿缺材质的默认方块冒充已就绪。
pub struct CanvasTileContent<'a> {
    pub tile: usize,
    pub objects: &'a [CanvasSceneObject<f64>],
}

/// 宿主持有双精度权威源；base 不含任何瓦片对象，可包含建筑、角色与灯光。
pub struct CanvasTileScene<'a> {
    pub hierarchy: &'a TileHierarchy,
    pub base: &'a CanvasWorldSceneSnapshot,
    pub contents: &'a [CanvasTileContent<'a>],
}

#[derive(Clone, Copy, Debug)]
pub struct CanvasTileOptions {
    pub maximum_error_pixels: f64,
    pub budget: TileSelectionBudget,
}

impl Default for CanvasTileOptions {
    fn default() -> Self {
        Self {
            maximum_error_pixels: 2.0,
            budget: TileSelectionBudget::default(),
        }
    }
}

/// 不完整切面只产生加载请求，保留上一次已发布场景；不算一次完整渲染成功。
#[derive(Debug)]
pub struct CanvasTileUpdate {
    pub selection: TileSelection,
    pub scene_changed: bool,
}
