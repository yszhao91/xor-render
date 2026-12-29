//! 同版获准租约映射图目录；实际GPU创建只能消费这些相同身份。
use super::{SceneRenderer, TargetFramePlan};
use crate::{
    canvas_wgpu::{scene::targets::AttachmentRole, views::FrameViewsPlan, CanvasRenderError},
    production::{
        AuxiliaryGraphBuffer, AuxiliaryGraphFormat, AuxiliaryGraphLayout, AuxiliaryGraphTexture,
        AuxiliaryGraphView,
    },
};
use std::sync::Arc;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_auxiliary_graph_layout(
        &self,
        plan: &TargetFramePlan,
        views: &FrameViewsPlan,
        source_ids: Option<AuxiliaryGraphBuffer>,
    ) -> Result<Arc<AuxiliaryGraphLayout>, CanvasRenderError> {
        let current = self.graph.auxiliary_outputs_layout();
        if matches!(plan, TargetFramePlan::NoRender) || views.auxiliary_outputs().is_empty() {
            return Ok(if current.enabled() {
                Arc::new(AuxiliaryGraphLayout::default())
            } else {
                current.clone()
            });
        }
        let (extent, samples, shared_main_depth) = match plan {
            TargetFramePlan::Replace { layout, .. } => (
                layout.extent(),
                layout.sample_count(),
                layout.shared_surface_depth(),
            ),
            TargetFramePlan::Reuse => {
                let targets = self.targets.as_ref().expect("Reuse必须有当前真实附件");
                (
                    [targets.width, targets.height],
                    targets.scene_sample_count(),
                    targets.screen_ao_enabled(),
                )
            }
            TargetFramePlan::NoRender => unreachable!(),
        };
        let split = match plan {
            TargetFramePlan::Replace { layout, .. } => layout.split,
            TargetFramePlan::Reuse => self
                .targets
                .as_ref()
                .and_then(|t| t.auxiliary.as_ref())
                .is_some_and(|a| a.split().is_some()),
            TargetFramePlan::NoRender => false,
        };
        let allocation = |role| {
            let (lease, format) = match plan {
                TargetFramePlan::Replace {
                    allocations,
                    layout,
                } => {
                    let role = match role {
                        AttachmentRole::AuxiliaryIdSource if layout.direct_id => {
                            AttachmentRole::AuxiliaryId
                        }
                        AttachmentRole::AuxiliaryMotionSource if layout.direct_history => {
                            AttachmentRole::AuxiliaryMotion
                        }
                        AttachmentRole::AuxiliaryPredictedDepthSource if layout.direct_history => {
                            AttachmentRole::AuxiliaryPredictedDepth
                        }
                        _ => role,
                    };
                    let role = if shared_main_depth && role == AttachmentRole::AuxiliaryDepthSource
                    {
                        AttachmentRole::Depth
                    } else {
                        role
                    };
                    let entry = allocations.get(role)?;
                    (entry.lease(), entry.key().format)
                }
                TargetFramePlan::Reuse => {
                    let owner = self
                        .targets
                        .as_ref()?
                        .auxiliary
                        .as_ref()?
                        .allocation(role)?;
                    (owner.lease(), owner.key().format)
                }
                TargetFramePlan::NoRender => return None,
            };
            Some((lease.id(), lease.bytes(), format))
        };
        let light_pair = |first: u8| {
            [first, first + 1].map(|i| {
                let (id, bytes, format) = allocation(AttachmentRole::SurfaceMemo(i))
                    .expect("同版表面必须有两份辐亮度附件");
                debug_assert_eq!(format, wgpu::TextureFormat::Rgba32Float);
                (id, bytes)
            })
        };
        let split_light = split.then(|| light_pair(0));
        let deferred_material = match plan {
            TargetFramePlan::Replace { layout, .. } => layout.deferred,
            TargetFramePlan::Reuse => self
                .targets
                .as_ref()
                .and_then(|t| t.auxiliary.as_ref())
                .is_some_and(|a| a.deferred().is_some()),
            TargetFramePlan::NoRender => false,
        }
        .then(|| light_pair(2));
        let texture = |role| -> Option<AuxiliaryGraphTexture> {
            let (allocation_id, logical_bytes, format) = allocation(role)?;
            let format = match format {
                wgpu::TextureFormat::Depth32Float => AuxiliaryGraphFormat::Depth32Float,
                wgpu::TextureFormat::R32Float => AuxiliaryGraphFormat::R32Float,
                wgpu::TextureFormat::Rgba16Float => AuxiliaryGraphFormat::Rgba16Float,
                wgpu::TextureFormat::R32Uint => AuxiliaryGraphFormat::R32Uint,
                wgpu::TextureFormat::Rg16Uint => AuxiliaryGraphFormat::Rg16Uint,
                _ => unreachable!("辅助附件严格冻结格式"),
            };
            Some(AuxiliaryGraphTexture {
                allocation_id,
                logical_bytes,
                format,
            })
        };
        use AttachmentRole::*;
        // 稳态比较最多16个view的固定metadata和8个身份；不重建Vec/Arc。
        let enabled = views
            .views()
            .iter()
            .filter(|view| !view.auxiliary_outputs.is_empty());
        let matches = current.deferred_material == deferred_material
            && current.split_light == split_light
            && current.shared_main_depth == shared_main_depth
            && current.source_ids() == source_ids
            && current.views().len() == enabled.clone().count()
            && current
                .views()
                .iter()
                .zip(enabled.clone())
                .all(|(old, view)| {
                    let requested = view.auxiliary_outputs;
                    old.output_slot == view.output_slot
                        && old.view_id == views.requests()[view.output_slot as usize].id
                        && old.extent == extent
                        && old.rect == view.rect
                        && old.requested == requested
                        && old.source_sample_count == samples
                        && Some(old.source_depth) == texture(AuxiliaryDepthSource)
                        && old.source_normal_roughness
                            == requested
                                .normal_roughness
                                .then(|| texture(AuxiliaryNormalSource))
                                .flatten()
                        && old.source_object_id
                            == requested
                                .object_id
                                .then(|| texture(AuxiliaryIdSource))
                                .flatten()
                        && old.source_motion_vectors
                            == requested
                                .motion_vectors
                                .then(|| texture(AuxiliaryMotionSource))
                                .flatten()
                        && old.source_predicted_previous_depth
                            == view
                                .temporal_aa
                                .then(|| texture(AuxiliaryPredictedDepthSource))
                                .flatten()
                        && old.predicted_previous_depth
                            == view
                                .temporal_aa
                                .then(|| texture(AuxiliaryPredictedDepth))
                                .flatten()
                        && old.motion_vectors
                            == requested
                                .motion_vectors
                                .then(|| texture(AuxiliaryMotion))
                                .flatten()
                        && old.depth == requested.depth.then(|| texture(AuxiliaryDepth)).flatten()
                        && old.normal_roughness
                            == requested
                                .normal_roughness
                                .then(|| texture(AuxiliaryNormal))
                                .flatten()
                        && old.object_id
                            == requested.object_id.then(|| texture(AuxiliaryId)).flatten()
                });
        if matches {
            return Ok(current.clone());
        }
        let entries = enabled
            .map(|view| {
                let requested = view.auxiliary_outputs;
                AuxiliaryGraphView {
                    output_slot: view.output_slot,
                    view_id: views.requests()[view.output_slot as usize].id.clone(),
                    extent,
                    rect: view.rect,
                    requested,
                    source_sample_count: samples,
                    source_depth: texture(AuxiliaryDepthSource)
                        .expect("任意辅助请求都有已获准源深度"),
                    source_normal_roughness: requested
                        .normal_roughness
                        .then(|| texture(AuxiliaryNormalSource))
                        .flatten(),
                    source_object_id: requested
                        .object_id
                        .then(|| texture(AuxiliaryIdSource))
                        .flatten(),
                    source_motion_vectors: requested
                        .motion_vectors
                        .then(|| texture(AuxiliaryMotionSource))
                        .flatten(),
                    source_predicted_previous_depth: view
                        .temporal_aa
                        .then(|| texture(AuxiliaryPredictedDepthSource))
                        .flatten(),
                    predicted_previous_depth: view
                        .temporal_aa
                        .then(|| texture(AuxiliaryPredictedDepth))
                        .flatten(),
                    motion_vectors: requested
                        .motion_vectors
                        .then(|| texture(AuxiliaryMotion))
                        .flatten(),
                    depth: requested.depth.then(|| texture(AuxiliaryDepth)).flatten(),
                    normal_roughness: requested
                        .normal_roughness
                        .then(|| texture(AuxiliaryNormal))
                        .flatten(),
                    object_id: requested.object_id.then(|| texture(AuxiliaryId)).flatten(),
                }
            })
            .collect();
        AuxiliaryGraphLayout::new(entries, source_ids)
            .map(|mut layout| {
                layout.shared_main_depth = shared_main_depth;
                layout.split_light = split_light;
                layout.deferred_material = deferred_material;
                Arc::new(layout)
            })
            .map_err(|_| CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "辅助附件图目录的身份、尺寸、请求或源目录不一致",
            })
    }
}
