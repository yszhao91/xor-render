//! 原route标签证明；变化输入未重新认证的旧root只能fail-open。
use super::{SceneUpdatePlan, UpdateKind};
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu::scene) fn spatial_topology_stable(&self) -> bool {
        matches!(&self.kind, UpdateKind::Clean | UpdateKind::Delta(_))
    }
    pub(in crate::canvas_wgpu::scene) fn spatial_bounds_unchanged(&self) -> bool {
        matches!(&self.kind, UpdateKind::Clean)
    }
}
