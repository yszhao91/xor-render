/// 中文说明：视口
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

impl Viewport {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            min_depth: 0.0,
            max_depth: 1.0,
        }
    }

    pub fn with_depth(mut self, min_depth: f32, max_depth: f32) -> Self {
        self.min_depth = min_depth;
        self.max_depth = max_depth;
        self
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.width / self.height
    }
}

/// 中文说明：裁剪矩形
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scissor {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Scissor {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn from_viewport(viewport: &Viewport) -> Self {
        Self {
            x: viewport.x as i32,
            y: viewport.y as i32,
            width: viewport.width as u32,
            height: viewport.height as u32,
        }
    }
}

/// 中文说明：清除颜色
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ClearColor {
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn black() -> Self {
        Self::new(0.0, 0.0, 0.0, 1.0)
    }

    pub fn white() -> Self {
        Self::new(1.0, 1.0, 1.0, 1.0)
    }

    pub fn transparent() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }

    pub fn as_array(&self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

impl Default for ClearColor {
    fn default() -> Self {
        Self::black()
    }
}

/// 中文说明：颜色附件
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorAttachment {
    pub clear_color: ClearColor,
    pub load_op: LoadOp,
    pub store_op: StoreOp,
}

impl ColorAttachment {
    pub fn new(clear_color: ClearColor) -> Self {
        Self {
            clear_color,
            load_op: LoadOp::Clear,
            store_op: StoreOp::Store,
        }
    }

    pub fn with_ops(mut self, load_op: LoadOp, store_op: StoreOp) -> Self {
        self.load_op = load_op;
        self.store_op = store_op;
        self
    }
}

/// 中文说明：深度附件
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthAttachment {
    pub clear_depth: f32,
    pub load_op: LoadOp,
    pub store_op: StoreOp,
}

impl DepthAttachment {
    pub fn new(clear_depth: f32) -> Self {
        Self {
            clear_depth,
            load_op: LoadOp::Clear,
            store_op: StoreOp::Store,
        }
    }

    pub fn with_ops(mut self, load_op: LoadOp, store_op: StoreOp) -> Self {
        self.load_op = load_op;
        self.store_op = store_op;
        self
    }
}

impl Default for DepthAttachment {
    fn default() -> Self {
        Self::new(1.0)
    }
}

/// 中文说明：加载操作
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOp {
    Load,
    Clear,
    DontCare,
}

/// 中文说明：存储操作
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreOp {
    Store,
    DontCare,
}

/// 中文说明：渲染通道
#[derive(Debug, Clone, PartialEq)]
pub struct RenderPass {
    pub color_attachments: Vec<ColorAttachment>,
    pub depth_attachment: Option<DepthAttachment>,
    pub viewport: Viewport,
    pub scissor: Option<Scissor>,
}

impl RenderPass {
    pub fn new(viewport: Viewport) -> Self {
        Self {
            color_attachments: vec![],
            depth_attachment: None,
            viewport,
            scissor: None,
        }
    }

    pub fn with_color(mut self, attachment: ColorAttachment) -> Self {
        self.color_attachments.push(attachment);
        self
    }

    pub fn with_depth(mut self, attachment: DepthAttachment) -> Self {
        self.depth_attachment = Some(attachment);
        self
    }

    pub fn with_scissor(mut self, scissor: Scissor) -> Self {
        self.scissor = Some(scissor);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewport() {
        let viewport = Viewport::new(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(viewport.width, 1920.0);
        assert_eq!(viewport.height, 1080.0);
        assert!((viewport.aspect_ratio() - 16.0 / 9.0).abs() < 0.01);
    }

    #[test]
    fn test_viewport_with_depth() {
        let viewport = Viewport::new(0.0, 0.0, 800.0, 600.0).with_depth(0.1, 0.9);
        assert_eq!(viewport.min_depth, 0.1);
        assert_eq!(viewport.max_depth, 0.9);
    }

    #[test]
    fn test_scissor() {
        let scissor = Scissor::new(10, 20, 640, 480);
        assert_eq!(scissor.x, 10);
        assert_eq!(scissor.width, 640);
    }

    #[test]
    fn test_scissor_from_viewport() {
        let viewport = Viewport::new(0.0, 0.0, 1024.0, 768.0);
        let scissor = Scissor::from_viewport(&viewport);
        assert_eq!(scissor.width, 1024);
        assert_eq!(scissor.height, 768);
    }

    #[test]
    fn test_clear_color() {
        let color = ClearColor::black();
        assert_eq!(color.as_array(), [0.0, 0.0, 0.0, 1.0]);

        let white = ClearColor::white();
        assert_eq!(white.r, 1.0);
    }

    #[test]
    fn test_color_attachment() {
        let attachment = ColorAttachment::new(ClearColor::black());
        assert_eq!(attachment.load_op, LoadOp::Clear);
        assert_eq!(attachment.store_op, StoreOp::Store);
    }

    #[test]
    fn test_depth_attachment() {
        let attachment = DepthAttachment::new(1.0);
        assert_eq!(attachment.clear_depth, 1.0);
        assert_eq!(attachment.load_op, LoadOp::Clear);
    }

    #[test]
    fn test_render_pass() {
        let viewport = Viewport::new(0.0, 0.0, 800.0, 600.0);
        let pass = RenderPass::new(viewport)
            .with_color(ColorAttachment::new(ClearColor::black()))
            .with_depth(DepthAttachment::default());

        assert_eq!(pass.color_attachments.len(), 1);
        assert!(pass.depth_attachment.is_some());
    }
}
