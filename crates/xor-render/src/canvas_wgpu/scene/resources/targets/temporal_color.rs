//! 颜色联合图从已准入的原Target票据取得真实身份，创建不能换另一个owner。
use super::{SceneRenderer, TargetFramePlan};
use crate::canvas_wgpu::scene::targets::AttachmentRole;
use crate::production::{AuxiliaryGraphFormat, AuxiliaryGraphTexture, TemporalColorGraphSources};

impl SceneRenderer {
    /// 只有实际TAA附件版本有颜色图来源；NoRender不新增或读取私有附件。
    pub(in crate::canvas_wgpu) fn plan_temporal_color_sources(
        &self,
        plan: &TargetFramePlan,
    ) -> Option<TemporalColorGraphSources> {
        let (extent, sample_count, enabled) = match plan {
            TargetFramePlan::NoRender => return None,
            TargetFramePlan::Replace { layout, .. } => {
                (layout.extent(), layout.sample_count(), layout.temporal_aa())
            }
            TargetFramePlan::Reuse => {
                let t = self.targets.as_ref().expect("Reuse actual targets");
                (
                    [t.width, t.height],
                    t.scene_sample_count(),
                    t.reactive_view().is_some(),
                )
            }
        };
        if !enabled {
            return None;
        }
        let texture = |role| {
            let (lease, format) = match plan {
                TargetFramePlan::Replace { allocations, .. } => {
                    let p = allocations.get(role)?;
                    (p.lease(), p.key().format)
                }
                TargetFramePlan::Reuse => {
                    let p = self.targets.as_ref()?.allocation(role)?;
                    (p.lease(), p.key().format)
                }
                TargetFramePlan::NoRender => return None,
            };
            Some(AuxiliaryGraphTexture {
                allocation_id: lease.id(),
                logical_bytes: lease.bytes(),
                format: match format {
                    wgpu::TextureFormat::Rgba16Float => AuxiliaryGraphFormat::Rgba16Float,
                    wgpu::TextureFormat::Depth32Float => AuxiliaryGraphFormat::Depth32Float,
                    wgpu::TextureFormat::R8Unorm => AuxiliaryGraphFormat::R8Unorm,
                    _ => unreachable!("TAA主附件冻结格式"),
                },
            })
        };
        Some(TemporalColorGraphSources {
            extent,
            sample_count,
            hdr: texture(AttachmentRole::Hdr).expect("获准HDR票据"),
            main_depth: texture(AttachmentRole::Depth).expect("获准主深度票据"),
            reactive_source: texture(AttachmentRole::ReactiveSource),
            reactive: texture(AttachmentRole::Reactive).expect("获准Reactive票据"),
        })
    }
}
