//! 不依赖GPU或UI的逐视图作者相机；层只保留在同一相机数据中。
use crate::{canvas::CanvasVisibilityDistance, canvas_scene::CanvasSceneCamera};

/// 独立画布相机及显式跳切修订；连续pose运动不应每帧增加cut修订。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RenderViewCamera<Coordinate = f32> {
    pub camera: CanvasSceneCamera<Coordinate>,
    #[serde(default)]
    pub cut_revision: u64,
    /// 显式世界距离上限；旧保存数据及未提供独立相机的请求保持关闭。
    #[serde(default, skip_serializing_if = "CanvasVisibilityDistance::is_disabled")]
    pub visibility_distance: CanvasVisibilityDistance,
}
