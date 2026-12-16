//! 层次瓦片接入既有世界渲染入口；源数据、资源驻留与像素绘制各归原 Owner。
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera, CanvasSceneObject};
use crate::canvas_world::CanvasWorldSceneSnapshot;
use rcmg_geometry::{ClipDepthRange, Frustum};
use rcmg_spatial::tile_hierarchy::{TileFocus, TileProjection, TileView};
use rcmg_spatial::tile_hierarchy::{TileHierarchy, TileSelection, TileSelectionBudget};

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

impl CanvasSceneCamera<f64> {
    /// 按真实视口和作者反向深度投影准备请求排序。先消去世界平移，保持 m 和原视轴。
    pub fn tile_view(
        self,
        extent: [u32; 2],
        maximum_error_pixels: f64,
    ) -> Result<(TileView, TileFocus), String> {
        let position = self.position;
        let target = self
            .target
            .map(|t| core::array::from_fn(|i| (t[i] - position[i]) as f32));
        let camera = self.with_coordinates([0.; 3], target);
        let (_, _, _, matrix) =
            crate::canvas::author_camera::resolve_author_camera(camera, extent)?;
        let frustum = Frustum::try_from_matrix_with_depth(matrix, ClipDepthRange::ZeroToOne)
            .map_err(|e| e.to_string())?;
        let projection = match camera.projection {
            CanvasProjection::Perspective {
                vertical_fov_degrees,
                ..
            } => TileProjection::Perspective {
                vertical_fov_radians: f64::from(vertical_fov_degrees).to_radians(),
            },
            CanvasProjection::Orthographic { vertical_size, .. } => TileProjection::Orthographic {
                vertical_size: f64::from(vertical_size),
            },
        };
        Ok((
            TileView {
                position,
                height_pixels: extent[1],
                projection,
                maximum_error_pixels,
            },
            TileFocus {
                relative_frustum: Some(frustum),
                opaque_radius_m: None,
            },
        ))
    }
}
