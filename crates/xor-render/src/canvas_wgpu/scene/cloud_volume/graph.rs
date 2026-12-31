//! 物理只读分配与同帧图一并安装；在途读取者通过原组0租约保住旧版本。
use super::{CloudPlan, SceneRenderer};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn cloud_graph_allocation(
        &self,
        cloud: &CloudPlan,
    ) -> Option<u64> {
        match cloud {
            CloudPlan::Reuse => self.pipelines.cloud_volume.as_ref().map(|v| v.lease.id()),
            CloudPlan::Clear => None,
            CloudPlan::Install { lease, .. } => Some(lease.id()),
        }
    }
}
