//! 借原有界挂起日志的实际目标与同预算票据；不把取消receipt当作没有重放。
use super::*;
#[derive(Clone)]
pub(in crate::canvas_wgpu) enum ReflectionProbeReplayWrite {
    Texture {
        lease: ResourceLease,
        extent: [u32; 2],
    },
    Parameters {
        lease: ResourceLease,
    },
}
impl ReflectionProbeReplayWrite {
    pub(in crate::canvas_wgpu) fn lease(&self) -> &ResourceLease {
        match self {
            Self::Texture { lease, .. } | Self::Parameters { lease } => lease,
        }
    }
}
impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn pending_reflection_probe_replay_graph_writes(
        &self,
    ) -> Vec<ReflectionProbeReplayWrite> {
        let mut seen = std::collections::HashSet::new();
        let mut result = Vec::new();
        for pending in &self.pool.pending {
            for transfer in &pending.frame.transfers {
                let value = match transfer {
                    UploadTransfer::Texture(c)
                        if c.receipt
                            .as_ref()
                            .is_some_and(|r| r.domain() == CopyDomain::EnvironmentSource) =>
                    {
                        c.target_lease.as_ref().map(|lease| {
                            assert_eq!(c.target.format(), wgpu::TextureFormat::Rgba16Float);
                            assert_eq!(c.target.depth_or_array_layers(), 1);
                            ReflectionProbeReplayWrite::Texture {
                                lease: lease.clone(),
                                extent: [c.target.width(), c.target.height()],
                            }
                        })
                    }
                    UploadTransfer::Copy(c)
                        if c.receipt
                            .as_ref()
                            .is_some_and(|r| r.domain() == CopyDomain::EnvironmentParameters) =>
                    {
                        c.target_lease.as_ref().map(|lease| {
                            assert_eq!(lease.bytes(), c.target.size());
                            ReflectionProbeReplayWrite::Parameters {
                                lease: lease.clone(),
                            }
                        })
                    }
                    _ => None,
                };
                if let Some(value) = value {
                    if seen.insert(value.lease().allocation_identity()) {
                        result.push(value);
                    }
                }
            }
        }
        result
    }
}
