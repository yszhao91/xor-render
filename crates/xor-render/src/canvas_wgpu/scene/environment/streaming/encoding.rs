//! 源Copy只记录自身回执；Compute保留绝对recipe切片和独立取消事实。
use super::super::state::EnvironmentState;
use super::{
    access::BatchAccessPlan,
    completion::CookBatchToken,
    state::PendingBatch,
    types::{BatchPlan, BatchRange},
    upload_plan::HdrRowsPlan,
};
use crate::canvas_wgpu::uploads::{EnvironmentSourceRows, FrameUploads};

impl EnvironmentState {
    pub(super) fn schedule_bounded_batch(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        batch: BatchPlan,
        rows: Option<HdrRowsPlan>,
        access: Option<BatchAccessPlan>,
        batch_id: u64,
    ) {
        let candidate = self
            .stream
            .candidate
            .as_mut()
            .expect("已获准batch持完整候选");
        self.stream.last_batch = batch_id;
        self.stream.next_batch = batch_id + 1;
        self.stream.graph = Some((
            access.expect("已获准batch有精确子资源合同"),
            batch.range,
            candidate.current.version.version_id,
        ));
        match batch.range {
            BatchRange::SourceRows { .. } => {
                let rows = rows.expect("源行范围已在首次prepare之前验证");
                let scratch = candidate
                    .current
                    .scratch
                    .as_ref()
                    .expect("源batch持panorama");
                uploads.retain_resource(scratch.panorama.lease.clone());
                let receipt = uploads.write_environment_source_rows(
                    encoder,
                    &scratch.panorama.texture,
                    EnvironmentSourceRows {
                        full_extent: rows.full_extent,
                        origin_y: rows.origin_y,
                        row_count: rows.row_count,
                        data: &candidate.asset.rgba16f_le()[rows.source_range],
                    },
                );
                candidate.batch = Some(PendingBatch::Source {
                    range: batch.range,
                    receipt,
                });
                self.last.source_uploaded_bytes = batch.source_copy_bytes;
            }
            BatchRange::Recipes { start, end } => {
                let repeated = matches!(&candidate.batch, Some(PendingBatch::Cook { range, token }) if *range == batch.range && !token.is_completed() && !token.is_pending());
                let token = CookBatchToken::default();
                candidate.batch = Some(PendingBatch::Cook {
                    range: batch.range,
                    token: token.clone(),
                });
                self.scheduled_cook = candidate.current.scratch.clone();
                self.scheduled_range = Some(super::state::ScheduledRange {
                    version: candidate.current.version.clone(),
                    start,
                    end,
                    token,
                    device_epoch: self.stream.device_epoch,
                    batch_id,
                    repeated,
                });
            }
        }
    }
}
