/// 中文说明：混合因子
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendFactor {
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    DstColor,
    OneMinusDstColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    DstAlpha,
    OneMinusDstAlpha,
}

/// 中文说明：混合操作
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendOp {
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
}

/// 中文说明：混合状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendState {
    pub enabled: bool,
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub color_op: BlendOp,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
    pub alpha_op: BlendOp,
}

impl BlendState {
    pub fn opaque() -> Self {
        Self {
            enabled: false,
            src_color: BlendFactor::One,
            dst_color: BlendFactor::Zero,
            color_op: BlendOp::Add,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            alpha_op: BlendOp::Add,
        }
    }

    pub fn alpha_blend() -> Self {
        Self {
            enabled: true,
            src_color: BlendFactor::SrcAlpha,
            dst_color: BlendFactor::OneMinusSrcAlpha,
            color_op: BlendOp::Add,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::OneMinusSrcAlpha,
            alpha_op: BlendOp::Add,
        }
    }

    pub fn additive() -> Self {
        Self {
            enabled: true,
            src_color: BlendFactor::SrcAlpha,
            dst_color: BlendFactor::One,
            color_op: BlendOp::Add,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::One,
            alpha_op: BlendOp::Add,
        }
    }
}

impl Default for BlendState {
    fn default() -> Self {
        Self::opaque()
    }
}

/// 中文说明：比较函数
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareFunc {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}

/// 中文说明：深度模板状态
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthStencilState {
    pub depth_test_enabled: bool,
    pub depth_write_enabled: bool,
    pub depth_compare: CompareFunc,
    pub stencil_enabled: bool,
}

impl DepthStencilState {
    pub fn depth_test() -> Self {
        Self {
            depth_test_enabled: true,
            depth_write_enabled: true,
            depth_compare: CompareFunc::Less,
            stencil_enabled: false,
        }
    }

    pub fn depth_read_only() -> Self {
        Self {
            depth_test_enabled: true,
            depth_write_enabled: false,
            depth_compare: CompareFunc::Less,
            stencil_enabled: false,
        }
    }

    pub fn disabled() -> Self {
        Self {
            depth_test_enabled: false,
            depth_write_enabled: false,
            depth_compare: CompareFunc::Always,
            stencil_enabled: false,
        }
    }
}

impl Default for DepthStencilState {
    fn default() -> Self {
        Self::depth_test()
    }
}

/// 中文说明：剔除模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CullMode {
    None,
    Front,
    Back,
}

/// 中文说明：正面定义
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontFace {
    Clockwise,
    CounterClockwise,
}

/// 中文说明：光栅化状态
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RasterizerState {
    pub cull_mode: CullMode,
    pub front_face: FrontFace,
    pub depth_bias: f32,
    pub depth_bias_slope_scale: f32,
}

impl RasterizerState {
    pub fn new(cull_mode: CullMode, front_face: FrontFace) -> Self {
        Self {
            cull_mode,
            front_face,
            depth_bias: 0.0,
            depth_bias_slope_scale: 0.0,
        }
    }

    pub fn with_depth_bias(mut self, bias: f32, slope_scale: f32) -> Self {
        self.depth_bias = bias;
        self.depth_bias_slope_scale = slope_scale;
        self
    }
}

impl Default for RasterizerState {
    fn default() -> Self {
        Self::new(CullMode::Back, FrontFace::CounterClockwise)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blend_state_opaque() {
        let state = BlendState::opaque();
        assert!(!state.enabled);
        assert_eq!(state.src_color, BlendFactor::One);
        assert_eq!(state.dst_color, BlendFactor::Zero);
    }

    #[test]
    fn test_blend_state_alpha() {
        let state = BlendState::alpha_blend();
        assert!(state.enabled);
        assert_eq!(state.src_color, BlendFactor::SrcAlpha);
        assert_eq!(state.dst_color, BlendFactor::OneMinusSrcAlpha);
    }

    #[test]
    fn test_blend_state_additive() {
        let state = BlendState::additive();
        assert!(state.enabled);
        assert_eq!(state.dst_color, BlendFactor::One);
    }

    #[test]
    fn test_depth_stencil_state() {
        let state = DepthStencilState::depth_test();
        assert!(state.depth_test_enabled);
        assert!(state.depth_write_enabled);
        assert_eq!(state.depth_compare, CompareFunc::Less);
    }

    #[test]
    fn test_depth_read_only() {
        let state = DepthStencilState::depth_read_only();
        assert!(state.depth_test_enabled);
        assert!(!state.depth_write_enabled);
    }

    #[test]
    fn test_rasterizer_state() {
        let state = RasterizerState::default();
        assert_eq!(state.cull_mode, CullMode::Back);
        assert_eq!(state.front_face, FrontFace::CounterClockwise);
    }

    #[test]
    fn test_rasterizer_with_depth_bias() {
        let state = RasterizerState::default().with_depth_bias(1.0, 0.5);
        assert_eq!(state.depth_bias, 1.0);
        assert_eq!(state.depth_bias_slope_scale, 0.5);
    }
}
