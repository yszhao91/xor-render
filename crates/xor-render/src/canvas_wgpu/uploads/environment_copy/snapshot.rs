//! 只读当前实际待重放原日志；不从 candidate 身份过滤旧来源或重复扫描依赖。
use super::super::{FrameUploads, UploadTransfer};
use super::{CopyDomain, ENVIRONMENT_SOURCE_COPY_BUDGET};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct EnvironmentReplaySnapshot {
    pub source_bytes: u64,
    pub has_source_journal: bool,
    pub parameters_bytes: u64,
}

impl EnvironmentReplaySnapshot {
    pub(super) fn add(&mut self, transfer: &UploadTransfer) {
        let Some(receipt) = transfer.receipt() else {
            return;
        };
        self.add_receipt(receipt);
    }

    pub(super) fn add_receipt(&mut self, receipt: &super::CopyFragmentReceipt) {
        match receipt.domain() {
            // 材质候选沿原journal重放，但不属于环境源的独立8MiB额度。
            CopyDomain::MaterialTexture | CopyDomain::LightmapTexture => {}
            CopyDomain::EnvironmentSource => {
                self.has_source_journal = true;
                // 溢出保持最大哨兵，纯计划按8MiB早拒绝，不能回绕成合法小额。
                self.source_bytes = self.source_bytes.saturating_add(receipt.bytes());
            }
            CopyDomain::EnvironmentParameters => {
                self.parameters_bytes = self.parameters_bytes.saturating_add(receipt.bytes());
            }
        }
    }
}

impl FrameUploads<'_> {
    /// begin 完成非阻塞 poll / retirement 后，整帧纯计划只读一次此快照。
    /// 已 Complete 但未 retirement 的日志依然会被 replay，不能漏收其 bytes。
    pub(in crate::canvas_wgpu) fn environment_replay_snapshot(&self) -> EnvironmentReplaySnapshot {
        let mut snapshot = EnvironmentReplaySnapshot::default();
        for pending in &self.pool.pending {
            for transfer in &pending.frame.transfers {
                snapshot.add(transfer);
            }
        }
        snapshot
    }

    pub(super) fn assert_environment_source_admitted(&self, bytes: u64) {
        let snapshot = self.environment_replay_snapshot();
        assert!(
            !snapshot.has_source_journal,
            "旧环境 source journal 未退役，不允许新增行"
        );
        let mut current = EnvironmentReplaySnapshot::default();
        for transfer in &self.transfers {
            current.add(transfer);
        }
        assert!(
            current
                .source_bytes
                .checked_add(bytes)
                .is_some_and(|total| total <= ENVIRONMENT_SOURCE_COPY_BUDGET),
            "环境源 Copy 纯计划必须先准入8MiB额度"
        );
    }
}
