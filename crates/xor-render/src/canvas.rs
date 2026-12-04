//! 渲染画布的引擎侧语义契约。
//!
//! 本模块不依赖任何 UI 实现。窗口系统或编辑器只需把逻辑画布转换为物理像素视口，
//! 渲染器即可在已有帧目标中编码场景、游戏或工具预览命令。

pub(crate) mod author_camera;
mod auxiliary_outputs;
mod view_camera;
mod visibility_distance;
pub use auxiliary_outputs::CanvasAuxiliaryOutputs;
pub use view_camera::RenderViewCamera;
pub use visibility_distance::{CanvasVisibilityDistance, CanvasVisibilityDistanceError};

/// 画布承担的渲染职责。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderCanvasProfile {
    #[default]
    Custom,
    TwoD,
    Scene3D,
    Cad,
    Game,
}

/// 帧目标中的物理像素区域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalCanvasRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalCanvasRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 将画布裁剪到当前帧目标，零面积区域不会产生渲染命令。
    pub fn clipped(self, target_width: u32, target_height: u32) -> Option<Self> {
        let x = self.x.min(target_width);
        let y = self.y.min(target_height);
        let right = self.x.saturating_add(self.width).min(target_width);
        let bottom = self.y.saturating_add(self.height).min(target_height);
        (right > x && bottom > y).then(|| Self::new(x, y, right - x, bottom - y))
    }
}

/// 一帧中的画布渲染请求。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderCanvasRequest<Coordinate = f32> {
    pub id: String,
    pub rect: PhysicalCanvasRect,
    pub profile: RenderCanvasProfile,
    pub clear_color: [f32; 4],
    /// 显式视图相机；缺失时继承宿主轨道相机与权威场景可见层。
    pub view_camera: Option<RenderViewCamera<Coordinate>>,
    /// 显式请求同帧最近表面附件；关闭时没有辅助附件成本。
    pub auxiliary_outputs: CanvasAuxiliaryOutputs,
}

/// 引擎侧规范化指针阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasPointerPhase {
    /// 原Canvas确认指针离开，只清悬停，不结束按键/作者手势。
    Leave,
    Move,
    Down,
    Up,
    Click,
    DoubleClick,
    Wheel,
}

/// 指针按键。悬停移动和滚轮没有活动按键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasPointerButton {
    Left,
    Right,
    Middle,
}

/// 视口输入所需的平台组合键快照。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CanvasPointerModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// 画布输入统一使用局部归一化坐标，避免引擎依赖窗口缩放规则。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasPointerInput {
    pub phase: CanvasPointerPhase,
    pub button: Option<CanvasPointerButton>,
    pub normalized_x: f32,
    pub normalized_y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub modifiers: CanvasPointerModifiers,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_rect_is_clipped_to_frame() {
        let rect = PhysicalCanvasRect::new(90, 40, 30, 80);
        assert_eq!(
            rect.clipped(100, 100),
            Some(PhysicalCanvasRect::new(90, 40, 10, 60))
        );
    }

    #[test]
    fn zero_area_rect_is_rejected() {
        assert_eq!(
            PhysicalCanvasRect::new(100, 20, 30, 40).clipped(100, 100),
            None
        );
    }
}
