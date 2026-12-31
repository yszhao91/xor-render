//! 指针、选择、Gizmo与相机命令的领域无关交互合同。
use super::CanvasSceneCamera;

/// Transform Gizmo 模式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CanvasGizmoMode {
    #[default]
    Hidden,
    Move,
    Rotate,
    Scale,
}

/// Canvas 指针的领域无关解释模式。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum CanvasInteractionMode {
    /// 常规相机、拾取与 Gizmo 交互。
    #[default]
    Navigate,
    /// 将左键和悬停位置投影到任意世界工作平面。
    Workplane { origin: [f32; 3], normal: [f32; 3] },
    /// 在工作平面上保留悬停坐标，同时执行单击和框选。
    SelectOnWorkplane { origin: [f32; 3], normal: [f32; 3] },
}

/// 编辑器视口可排队执行的相机语义命令。
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasCameraCommand {
    FocusObject(String),
    /// 使用全部匹配对象的真实边界聚焦，支持复合对象及不可绘制的拾取代理。
    FocusObjects(Vec<String>),
    FrameAll,
    /// 切换到专业 CAD 标准视图并保持当前焦点和可见尺度。
    StandardView(CanvasStandardView),
    /// 按完整可见场景拟合尺度后切换标准工程视图。
    FitStandardView(CanvasStandardView),
    /// 原子恢复一个完整相机状态。
    SetView(CanvasSceneCamera),
    /// 原专业Scene导航帧，只有显式View请求消费，不修改作者camera组件。
    Navigate(super::CanvasNavigationFrame),
}

/// 与宿主领域无关的标准工程视图。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasStandardView {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    Isometric,
}

/// Transform Gizmo 轴。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasGizmoAxis {
    X,
    Y,
    Z,
}

impl CanvasGizmoAxis {
    pub const fn direction(self) -> [f32; 3] {
        match self {
            Self::X => [1.0, 0.0, 0.0],
            Self::Y => [0.0, 1.0, 0.0],
            Self::Z => [0.0, 0.0, 1.0],
        }
    }
}

/// 一次连续 Gizmo 编辑的阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasGizmoPhase {
    Begin,
    Preview,
    Commit,
    /// 目标删除或不再可交互时终止预览；宿主只回滚本事务拥有的TRS。
    Cancel,
}

/// 通用场景对象在工作平面上的拖拽阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasObjectDragPhase {
    Begin,
    Preview,
    Commit,
    Cancel,
}

/// 渲染视口输出给宿主的领域无关对象拖拽。
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasObjectDragInteraction {
    pub object_id: String,
    pub phase: CanvasObjectDragPhase,
    pub start_world: [f32; 3],
    pub current_world: [f32; 3],
    pub delta_world: [f32; 3],
}

/// 三维场景的变换参照。缩放沿对象轴，避免向 TRS 写入剪切。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CanvasGizmoSpace {
    #[default]
    World,
    Local,
}

/// 同一次手势的附加分量，与主轴一起预览、提交和撤销。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum CanvasGizmoCoupling {
    #[default]
    Single,
    /// 平面移动的另一条正交轴及其累计作者长度。
    Plane { axis: CanvasGizmoAxis, amount: f32 },
    /// 三轴使用同一累计比例增量，保留原长宽高比例。
    UniformScale,
    /// 单个作者属性，amount 是该属性相对按下时的增量。
    Property(super::CanvasGuideProperty),
}

impl CanvasGizmoCoupling {
    /// 比较手柄身份，排除拖动中变化的累计量。
    pub fn same_handle(self, other: Self) -> bool {
        match (self, other) {
            (Self::Plane { axis: a, .. }, Self::Plane { axis: b, .. }) => a == b,
            _ => self == other,
        }
    }
}

/// 渲染视口输出给宿主的通用 Gizmo 编辑量。
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasGizmoInteraction {
    pub object_id: String,
    pub mode: CanvasGizmoMode,
    pub axis: CanvasGizmoAxis,
    pub phase: CanvasGizmoPhase,
    pub coupling: CanvasGizmoCoupling,
    /// None 保留旧的存储分量和 CAD 变换合同。
    pub space: Option<CanvasGizmoSpace>,
    /// 相对起点累计值：移动为gizmo_basis声明的作者长度单位，旋转为度、缩放为比例增量。
    pub amount: f32,
}

/// 一批 Canvas 输入产生的结果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CanvasInputOutcome {
    pub camera_changed: bool,
    /// 同事件真实视口/像素单位；只证明单位，不自动授予精确边点或遮挡资格。
    pub pointer_pixel_context: Option<super::CanvasPixelQueryContext>,
    /// 本帧发生了实体选择点击；即使没有命中对象也必须为 `true`。
    pub selection_requested: bool,
    pub picked_object_id: Option<String>,
    /// 显式最近Surface查询的阻挡原因；Some绝不能解释为空白或后景可编辑。
    /// Some时owner只表示阻挡来源，不授命中或写入；普通选择缺省None。
    pub pointer_surface_blocked_reason: Option<String>,
    /// 当前指针命中的可选择对象，不改变选择集。
    pub hovered_object_id: Option<String>,
    /// 本批真实指针/Cancel观察；false表示没有hover更新，不能用闲帧None清悬停。
    pub hover_requested: bool,
    /// 本帧主按钮双击命中的对象。
    pub double_clicked_object_id: Option<String>,
    /// 单击命中几何时的世界坐标；框选和纯屏幕空间曲线命中不提供该值。
    pub picked_world_position: Option<[f32; 3]>,
    /// 框选提交的对象集合；单击仍使用 `picked_object_id`。
    pub picked_object_ids: Vec<String>,
    /// `Shift/Ctrl/Command` 点击要求保留已有选择。
    pub selection_additive: bool,
    /// 单击射线在活动工作平面上的交点。
    pub selection_workplane_point: Option<[f32; 3]>,
    /// 与屏幕命中半径对应的工作平面世界长度。
    pub selection_workplane_tolerance: Option<f32>,
    /// 框选四角按起点、水平邻角、终点、垂直邻角排列的工作平面坐标。
    pub selection_workplane_quad: Option<[[f32; 3]; 4]>,
    /// 从右向左拖动表示交叉选择；从左向右表示完全包含。
    pub selection_crossing: bool,
    /// 正在拖动、尚未提交的工作平面框选四边形。
    pub selection_preview_workplane_quad: Option<[[f32; 3]; 4]>,
    /// 实时框选方向；`true` 表示右到左交叉选择。
    pub selection_preview_crossing: bool,
    /// 单击位置对应的有限相机射线。
    pub selection_ray: Option<CanvasSelectionRay>,
    /// 与选择像素半径对应的相邻有限相机射线。
    pub selection_tolerance_ray: Option<CanvasSelectionRay>,
    /// 框选矩形四角对应的有限相机射线。
    pub selection_volume_rays: Option<[CanvasSelectionRay; 4]>,
    pub gizmo_interactions: Vec<CanvasGizmoInteraction>,
    /// 可选择对象在活动工作平面上的拖拽阶段。
    pub object_drag_interactions: Vec<CanvasObjectDragInteraction>,
    /// 当前指针在活动工作平面上的世界坐标。
    pub workplane_hover: Option<[f32; 3]>,
    /// 当前屏幕吸附半径在活动工作平面上的世界长度。
    pub workplane_tolerance: Option<f32>,
    /// 本帧提交的工作平面左键取点。
    pub workplane_clicks: Vec<[f32; 3]>,
    /// 请求结束当前开放采点序列，通常由工作平面右键触发。
    pub workplane_finish_requested: bool,
}

/// Canvas 单击导出的有限世界空间射线。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasSelectionRay {
    /// 射线起点。
    pub origin: [f32; 3],
    /// 单位方向。
    pub direction: [f32; 3],
    /// 从近裁剪面到远裁剪面的最大距离。
    pub maximum_distance: f32,
}
