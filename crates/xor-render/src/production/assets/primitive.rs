//! 逻辑图元身份与GPU显示拓扑分开；没有三角面不能借退化三角冒充。
/// 每个子网格的作者显示语义；旧资源明确为Surface。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RenderPrimitiveBinding {
    /// 原三角表面及可选特征边，原显示风格语义不变。
    #[default]
    Surface,
    /// 真实独立LineList；固定1 physical px，不承诺DPI线宽/端帽或专业AA。
    AuthoredLinesNative,
    /// 真实Plane/Line边界的去索引Surface；位i只标相对顶点i的真实三角侧。
    /// mask不得含剖分对角/孔桥；材质UV/作者Topology不承载该显示元数据。
    SurfaceContours { side_mask: u8 },
    /// 点marker尚未实现，资产准入明确返回UnsupportedPrimitive。
    PointMarkersUnsupported,
}
impl RenderPrimitiveBinding {
    /// 三角表面才能参加PBR、表面投影与原LOD面政策。
    pub const fn is_surface(self) -> bool {
        matches!(self, Self::Surface | Self::SurfaceContours { .. })
    }
    /// 明确来源侧掩码；旧Surface和真实独立Line没有三角侧声明。
    pub const fn contour_mask(self) -> Option<u8> {
        match self {
            Self::SurfaceContours { side_mask } => Some(side_mask),
            _ => None,
        }
    }
    /// 原生作者线常显，不能与Surface的Wireframe/hover覆盖线混淆。
    pub const fn is_authored_line(self) -> bool {
        matches!(self, Self::AuthoredLinesNative)
    }
}
