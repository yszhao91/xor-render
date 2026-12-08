//! 作者表面、逻辑选择代理和显示反馈的领域无关职责；不混用光照/阴影位。

/// 交互角色只规定资格，不能绕过对象原selectable/visible/层遮罩或最后语义准入。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CanvasInteractionRole {
    /// 旧对象保留真实表面语义；只读表面仍阻挡背后的编辑对象。
    #[default]
    Surface,
    /// 控点/拓扑线等逻辑选择代理；可按原规则拾取，不伪装成三维作者表面。
    SelectionProxy,
    /// 选中/预选等纯显示反馈；既不被拾取，也不参加真实表面的遮挡排序。
    VisualFeedback,
    /// 网格/坐标轴等常驻展示辅助物；所有视口可显示，不参与拾取或表面遮挡查询。
    /// 按普通材质深度测试；与仅编辑器显示的选区反馈分开，不隐式修改阴影配置。
    DisplayHelper,
}

impl CanvasInteractionRole {
    /// 角色资格与selectable互为必要条件，不互相替代。
    pub const fn allows_picking(self) -> bool {
        !matches!(self, Self::VisualFeedback | Self::DisplayHelper)
    }

    /// 只有真实作者表面参与前景遮挡；serde据此保留旧场景的缺省字节。
    pub const fn is_surface(&self) -> bool {
        matches!(self, Self::Surface)
    }
}
