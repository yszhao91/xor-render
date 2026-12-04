//! 同一目标视口的像素单位快照；不保存选择、相机或另一个作者状态。
use crate::canvas::{PhysicalCanvasRect, RenderCanvasRequest};

/// 物理像素与逻辑像素严格区分；缺失此数据的旧入口不具有精确边点资格。
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasPixelQueryContext {
    view_id: String,
    rect: PhysicalCanvasRect,
    scale_factor: f32,
    pointer: [f32; 2],
    physical_radius: f32,
}

/// 像素上下文拒绝原因；不把错误输入夹值成有效选择。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasPixelContextError {
    EmptyViewport,
    InvalidUnits,
    InvalidPointer,
}
impl CanvasPixelQueryContext {
    /// 借同一事件的原UI scale及目标request；半径明确为逻辑像素。
    pub fn try_new(
        view: &RenderCanvasRequest,
        pointer: [f32; 2],
        scale_factor: f32,
        logical_radius: f32,
    ) -> Result<Self, CanvasPixelContextError> {
        if view.id.is_empty() || view.rect.width == 0 || view.rect.height == 0 {
            return Err(CanvasPixelContextError::EmptyViewport);
        }
        let physical_radius = scale_factor * logical_radius;
        if !scale_factor.is_finite()
            || scale_factor <= 0.
            || !logical_radius.is_finite()
            || logical_radius < 0.
            || !physical_radius.is_finite()
        {
            return Err(CanvasPixelContextError::InvalidUnits);
        }
        if pointer
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(CanvasPixelContextError::InvalidPointer);
        }
        let result = Self {
            view_id: view.id.clone(),
            rect: view.rect,
            scale_factor,
            pointer,
            physical_radius,
        };
        if result.adjacent_pointer().iter().any(|v| !v.is_finite()) {
            return Err(CanvasPixelContextError::InvalidUnits);
        }
        Ok(result)
    }
    /// 同一事件单位换到另一个真实指针；保留原物理半径，不经DPI除乘往返。
    pub fn at_pointer(&self, pointer: [f32; 2]) -> Result<Self, CanvasPixelContextError> {
        if pointer
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(CanvasPixelContextError::InvalidPointer);
        }
        let mut context = self.clone();
        context.pointer = pointer;
        if context.adjacent_pointer().iter().any(|v| !v.is_finite()) {
            return Err(CanvasPixelContextError::InvalidUnits);
        }
        Ok(context)
    }
    /// 上下文只可用于原view/rect，重排布局后不能解释旧输入。
    pub fn matches_view(&self, view: &RenderCanvasRequest) -> bool {
        self.view_id == view.id && self.rect == view.rect
    }
    /// 原输入所属视图身份。
    pub fn view_id(&self) -> &str {
        &self.view_id
    }
    /// 原未裁剪物理视口；不借其它Canvas或窗口尺寸替代。
    pub const fn rect(&self) -> PhysicalCanvasRect {
        self.rect
    }
    /// 原UI逻辑到物理比例，不从像素尺寸反猜。
    pub const fn scale_factor(&self) -> f32 {
        self.scale_factor
    }
    /// 同一原输入的局部归一化指针。
    pub const fn pointer(&self) -> [f32; 2] {
        self.pointer
    }
    /// 显式逻辑半径只换算一次后的物理半径。
    pub const fn physical_radius(&self) -> f32 {
        self.physical_radius
    }
    /// 视口局部连续物理坐标；不以floor后的GPU像素替代原指针。
    pub fn physical_pointer(&self) -> [f32; 2] {
        [
            self.pointer[0] * self.rect.width as f32,
            self.pointer[1] * self.rect.height as f32,
        ]
    }
    /// 相邻点只定义同一屏幕半径，可在边界外；不是另一个可点击像素。
    pub fn adjacent_pointer(&self) -> [f32; 2] {
        [
            self.pointer[0] + self.physical_radius / self.rect.width as f32,
            self.pointer[1],
        ]
    }
}

#[cfg(test)]
mod tests;
