//! 空间抗锯齿质量选择；不隐含时序历史、MSAA或采样数变化。

/// 编辑器与游戏共用的空间抗锯齿方式。
///
/// `Fxaa` 在曝光、Bloom及色调映射之后以sRGB感知颜色识别和过滤边缘，
/// 再解码为线性颜色交给宿主目标；只处理Scene3D/Game画布。
/// CAD画布始终走原色调映射路径，避免细线滤波和中间8位量化。
/// 文字/HUD应由宿主在场景后合成；该模式不解决运动闪烁或保证细纹理保真。
///
/// 调用：`ProductionRendererConfig { spatial_aa: SpatialAaMode::Fxaa, ..Default::default() }`。
/// 配置在渲染器构造时固定；启用新增每像素4B附件并受原附件全活版本预算约束。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpatialAaMode {
    /// 原直接色调映射；不分配空间AA中间附件，不添加空间AA Pass。
    #[default]
    Disabled,
    /// 固定12步质量搜索、对比早退出和亚像素过滤；可能降低细纹理锐度。
    Fxaa,
}
