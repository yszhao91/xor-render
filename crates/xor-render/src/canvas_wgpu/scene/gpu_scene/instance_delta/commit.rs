//! 消费已获准字段；真实Copy/Scatter沿现有版本租约及取消重放日志。
use super::ObjectTableDeltaPlan;
use crate::canvas_wgpu::{
    scene::gpu_scene::{GpuSceneTables, TableUpload},
    uploads::FrameUploads,
};

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn commit_instance_delta(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: ObjectTableDeltaPlan,
    ) -> TableUpload {
        assert_eq!(
            plan.scope,
            self.identities.scope(),
            "计划scope不能跨结构提交"
        );
        assert!(
            plan.leases[0].same_allocation(&self.transforms.lease)
                && plan.leases[1].same_allocation(&self.appearances.lease)
                && plan.leases[2].same_allocation(&self.metadata.lease),
            "字段计划必须消费同版表"
        );
        for (slot, metadata) in &plan.metadata.writes {
            self.identities.metadata[*slot] = *metadata;
        }
        let mut stats = self.transforms.update(encoder, uploads, plan.transforms);
        stats += self.appearances.update(encoder, uploads, plan.appearances);
        stats += self.metadata.update(encoder, uploads, plan.metadata);
        stats.records = plan.records;
        stats
    }
}
