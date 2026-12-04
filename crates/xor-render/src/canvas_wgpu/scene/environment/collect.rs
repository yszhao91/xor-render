//! 完成回调只发布原子事实；帧入口观察后释放当前scratch，不碰旧命令票据。
use super::state::EnvironmentState;

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn collect_completed(&mut self) {
        self.collect_sheen_completed();
        self.scheduled_cook = None;
        self.scheduled_range = None;
        if let Some(current) = &mut self.hdr {
            if current.version.completion.is_ready() && current.version.dfg.completion.is_ready() {
                // native命令/paired observer持有的同allocation Lease仍计费。
                current.scratch = None;
            }
        }
        if let Some(candidate) = &mut self.stream.candidate {
            let progress = candidate.progress();
            candidate.source_rows_completed = progress.source_rows_completed;
            candidate.recipe_prefix_completed = progress.recipe_prefix_completed;
            let completed = match &candidate.batch {
                Some(super::streaming::state::PendingBatch::Source { receipt, .. }) => {
                    receipt.is_completed()
                }
                Some(super::streaming::state::PendingBatch::Cook { token, .. }) => {
                    token.is_completed()
                }
                None => false,
            };
            // 取消range留作重试身份；只有真实完成才退原batch元数据。
            if completed {
                candidate.batch = None;
            }
            if candidate.complete(progress, candidate.parameter_receipt.is_completed()) {
                candidate.current.version.completion.completed();
                candidate.current.version.dfg.completion.completed();
                self.dfg = Some(candidate.current.version.dfg.clone());
                candidate.current.scratch = None;
            }
        }
    }
}
