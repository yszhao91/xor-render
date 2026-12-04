//! 来源从同一个纯Target计划取得；只在玻璃实际Render时需要。
use super::super::super::targets::AttachmentRole;
use super::{SceneRenderer, TargetFramePlan};
use crate::production::{AuxiliaryGraphFormat as F, AuxiliaryGraphTexture, GlassGraphSources};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_glass_sources(
        &self,
        plan: &TargetFramePlan,
        enabled: bool,
    ) -> Option<GlassGraphSources> {
        if !enabled {
            return None;
        }
        let (extent, samples) = match plan {
            TargetFramePlan::NoRender => return None,
            TargetFramePlan::Reuse => {
                let t = self.targets.as_ref().unwrap();
                ([t.width, t.height], t.scene_sample_count())
            }
            TargetFramePlan::Replace { layout, .. } => (layout.extent(), layout.sample_count()),
        };
        let get = |role, format| {
            let l = match plan {
                TargetFramePlan::Replace { allocations, .. } => {
                    allocations.get(role).unwrap().lease()
                }
                TargetFramePlan::Reuse => self
                    .targets
                    .as_ref()
                    .unwrap()
                    .allocation(role)
                    .unwrap()
                    .lease(),
                TargetFramePlan::NoRender => unreachable!(),
            };
            AuxiliaryGraphTexture {
                allocation_id: l.id(),
                logical_bytes: l.bytes(),
                format,
            }
        };
        Some(GlassGraphSources {
            extent,
            samples,
            hdr: get(AttachmentRole::Hdr, F::Rgba16Float),
            depth: get(AttachmentRole::Depth, F::Depth32Float),
        })
    }
}
