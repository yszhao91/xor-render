//! 相机投影与灯光的后端无关数据合同。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CanvasLightKind {
    Directional,
    Point,
    Spot,
}

/// 编辑器 Canvas 使用的灯光快照。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CanvasSceneLight<Coordinate = f32> {
    pub id: String,
    /// 直接照明的接收筛选；旧灯照亮全部所属层，零不会触发默认灯。
    #[serde(default = "super::CanvasLayerMask::default_light")]
    pub illumination_mask: super::CanvasLayerMask,
    /// 投影来源筛选；独立于照明资格，局部灯阴影仍需实际资源支持。
    #[serde(default = "super::CanvasLayerMask::default_light")]
    pub shadow_caster_mask: super::CanvasLayerMask,
    pub kind: CanvasLightKind,
    pub position: [Coordinate; 3],
    /// 光线传播方向；方向光和聚光灯使用。
    pub direction: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    pub spot_outer_angle_degrees: f32,
    /// CAD 等视口的主光可使用相机局部方向；普通灯光默认世界坐标。
    #[serde(default)]
    pub headlight: bool,
    pub enabled: bool,
    /// 真实Point/Spot阴影请求；旧灯保持关闭，不影响方向灯原配置。
    #[serde(
        default,
        skip_serializing_if = "super::CanvasLocalShadowSettings::is_default"
    )]
    pub local_shadow: super::CanvasLocalShadowSettings,
}

impl CanvasSceneLight {
    pub fn new(id: impl Into<String>, kind: CanvasLightKind) -> Self {
        Self {
            id: id.into(),
            illumination_mask: super::CanvasLayerMask::ALL,
            shadow_caster_mask: super::CanvasLayerMask::ALL,
            kind,
            position: [0.0; 3],
            direction: [-0.42, -0.82, -0.36],
            color: [1.0; 3],
            intensity: match kind {
                CanvasLightKind::Directional => 10_000.0,
                CanvasLightKind::Point | CanvasLightKind::Spot => 1_000.0,
            },
            range: 10.0,
            spot_outer_angle_degrees: 30.0,
            headlight: false,
            enabled: true,
            local_shadow: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CanvasProjection {
    Perspective {
        vertical_fov_degrees: f32,
        near: f32,
        far: f32,
    },
    Orthographic {
        vertical_size: f32,
        near: f32,
        far: f32,
    },
}

/// 运行时可选择提供的活动相机；缺失时 Canvas 保持自己的轨道相机状态。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "Coordinate: serde::Deserialize<'de>"))]
pub struct CanvasSceneCamera<Coordinate = f32> {
    /// 当前权威相机可见层；旧场景不筛掉任何所属层。
    #[serde(default = "super::CanvasLayerMask::default_camera")]
    pub cull_mask: super::CanvasLayerMask,
    pub position: [Coordinate; 3],
    pub rotation_degrees: [f32; 3],
    /// 显式观察目标；缺失时为兼容旧场景，仍从欧拉角推导方向。
    #[serde(default)]
    pub target: Option<[Coordinate; 3]>,
    /// 显式相机上方向，用于任意 CAD 工作平面的稳定正视图。
    #[serde(default)]
    pub up: Option<[f32; 3]>,
    pub projection: CanvasProjection,
}
