//! 命名银行复制使用原日志与原票据；帧图目录与真实重放遍历完全一致。
use super::*;
use std::collections::BTreeMap;
impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn write_named_parameters(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        lease: &ResourceLease,
        data: &[u8],
    ) {
        let start = self.transfers.len();
        self.retain_resource(lease.clone());
        self.write(encoder, target, 0, data);
        for transfer in &mut self.transfers[start..] {
            let UploadTransfer::Copy(copy) = transfer else {
                unreachable!("原write仅生成Buffer Copy");
            };
            copy.named_parameters = true;
            copy.target_lease = Some(lease.clone());
        }
    }
    pub(in crate::canvas_wgpu) fn pending_named_parameter_replay(&self) -> Vec<(u64, u64)> {
        let mut values = BTreeMap::new();
        for pending in &self.pool.pending {
            for transfer in &pending.frame.transfers {
                match transfer {
                    UploadTransfer::Copy(copy) if copy.named_parameters => {
                        let lease = copy
                            .target_lease
                            .as_ref()
                            .expect("命名银行Copy与原lease成对");
                        assert_eq!(copy.target.size(), lease.bytes());
                        values.insert(lease.id(), lease.bytes());
                    }
                    _ => {}
                }
            }
        }
        values.into_iter().collect()
    }
}
