//! 从原待重放日志提取实际目标；取消但仍由后续encoder依赖的条目也必须声明。
use super::*;
use std::collections::HashSet;

/// 同实际Texture与原收费凭证，不从bytes猜资源身份或新的预算分配。
#[derive(Clone)]
pub(in crate::canvas_wgpu) struct MaterialTextureReplayWrite {
    pub(in crate::canvas_wgpu) lease: ResourceLease,
    pub(in crate::canvas_wgpu) extent: [u32; 2],
    pub(in crate::canvas_wgpu) mip_count: u32,
    pub(in crate::canvas_wgpu) format: wgpu::TextureFormat,
}
impl FrameUploads<'_> {
    /// 与replay_pending遍历完全相同的挂起日志；不按receipt完成/取消状态漏掉真实Copy。
    /// begin已完成有界日志退休；仅此冷计划读目录，原重放与提交协议不改变。
    pub(in crate::canvas_wgpu) fn pending_material_texture_replay_graph_writes(
        &self,
    ) -> Vec<MaterialTextureReplayWrite> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for pending in &self.pool.pending {
            for transfer in &pending.frame.transfers {
                let UploadTransfer::Texture(copy) = transfer else {
                    continue;
                };
                if !copy
                    .receipt
                    .as_ref()
                    .is_some_and(|r| r.domain() == CopyDomain::MaterialTexture)
                {
                    continue;
                }
                let lease = copy
                    .target_lease
                    .as_ref()
                    .expect("自动候选Copy同原目标凭证");
                if !seen.insert(lease.allocation_identity()) {
                    continue;
                }
                assert_eq!(copy.target.depth_or_array_layers(), 1);
                assert_eq!(copy.target.sample_count(), 1);
                out.push(MaterialTextureReplayWrite {
                    lease: lease.clone(),
                    extent: [copy.target.width(), copy.target.height()],
                    mip_count: copy.target.mip_level_count(),
                    format: copy.target.format(),
                });
            }
        }
        out
    }
}
