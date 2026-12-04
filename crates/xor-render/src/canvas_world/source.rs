//! 世界作者源与世界射线；模板字段仍复用原公共合同。
use super::{CanvasWorldError, CanvasWorldFrame};
use crate::canvas_scene::{CanvasSceneSnapshot, CanvasSelectionRay};

/// f64 位置是唯一作者权威；局部网格顶点和方向仍为 f32。
/// 应由宿主持有并从此重新局部化，禁止用上次 f32 渲染快照迭代平移。
pub type CanvasWorldSceneSnapshot = CanvasSceneSnapshot<f64>;

/// 世界拾取射线保留 f64 起点；方向/距离不随原点平移。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasWorldSelectionRay {
    pub origin: [f64; 3],
    pub direction: [f32; 3],
    pub maximum_distance: f32,
}

impl CanvasWorldFrame {
    /// 将实际局部输入射线返回到作者世界；失败不产生部分结果。
    pub fn world_ray(
        self,
        ray: CanvasSelectionRay,
    ) -> Result<CanvasWorldSelectionRay, CanvasWorldError> {
        if !ray.direction.into_iter().all(f32::is_finite)
            || !ray.maximum_distance.is_finite()
            || ray.maximum_distance < 0.0
        {
            return Err(CanvasWorldError::NonFinitePosition);
        }
        Ok(CanvasWorldSelectionRay {
            origin: self.world_position(ray.origin)?,
            direction: ray.direction,
            maximum_distance: ray.maximum_distance,
        })
    }
}
