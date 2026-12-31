//! 作者层投递的编辑参考。所有长度使用 m，角度使用度，数据不属于场景序列化。
use super::CanvasSceneCamera;
use rcmg_core::Quat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasGuideProperty {
    LightRange,
    SpotOuterAngle,
    CameraFov,
    CameraOrthoSize,
    CameraNear,
    CameraFar,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CanvasColliderGuideShape {
    Box { half: [f32; 3] },
    Sphere { radius: f32 },
    Capsule { radius: f32, half_height: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct CanvasColliderGuide {
    pub center: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub shape: CanvasColliderGuideShape,
    pub sensor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CanvasEditorGuideSelection {
    pub entity_id: String,
    pub camera: Option<CanvasSceneCamera>,
    pub colliders: Vec<CanvasColliderGuide>,
    /// 两端是显式附件连接的父端、子端。世界坐标以米计。
    pub attachment: Option<[[f32; 3]; 2]>,
    pub editable: bool,
    /// 渲染长度到当前作者字段的换算，仅影响长度类手柄。
    pub metres_per_author_unit: f64,
}
impl CanvasEditorGuideSelection {
    /// 附件世界 TRS 属于父姿态，属性手柄仍可独立编辑。
    pub fn allows_transform(&self, entity_id: &str) -> bool {
        self.entity_id != entity_id || (self.editable && self.attachment.is_none())
    }
}

/// 最近一次实际绘制的参数控制点，以该视口左上为归一化原点。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct CanvasGuideHandleObservation {
    pub property: CanvasGuideProperty,
    pub normalized: [f32; 2],
    pub drag_direction: [f32; 2],
}

/// 与已有 Canvas 对象矩阵同序的刚体轴，不包含缩放。
pub fn canvas_gizmo_rotation(degrees: [f32; 3]) -> Quat<f32> {
    let [x, y, z] = degrees.map(f32::to_radians);
    Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x)
}
