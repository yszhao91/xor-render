//! 纯计划先保留存活逻辑view，再分配空槽；输出槽重排不串历史。
use super::state::{
    HistoryViewToken, LodViewHistory, LodViewHistoryPlan, ViewIdentity, ViewSignature,
};
use crate::canvas::RenderCanvasProfile;
use crate::canvas_wgpu::{CanvasRenderError, scene::MAX_VIEWPORTS, views::FrameViewsPlan};

struct HistoryInput<'a> {
    output_slot: usize,
    id: &'a str,
    profile: RenderCanvasProfile,
    cull_mask: u32,
    signature: ViewSignature,
}

impl HistoryInput<'_> {
    fn matches(&self, old: &ViewIdentity) -> bool {
        self.id == old.id.as_ref()
            && self.profile == old.profile
            && self.cull_mask == old.cull_mask
            && self.signature == old.signature
    }
}

impl LodViewHistory {
    pub(in crate::canvas_wgpu::scene) fn plan_active_views(
        &self,
        views: &FrameViewsPlan,
        catalog_replaced: bool,
        active: &[bool; MAX_VIEWPORTS],
    ) -> Result<LodViewHistoryPlan, CanvasRenderError> {
        let inputs = views
            .views()
            .iter()
            .filter(|view| active[view.output_slot as usize])
            .map(|view| HistoryInput {
                output_slot: view.output_slot as usize,
                id: &views.requests()[view.output_slot as usize].id,
                profile: view.profile,
                cull_mask: view.cull_mask,
                signature: super::signature::of(view),
            })
            .collect::<Vec<_>>();
        self.plan_inputs(&inputs, catalog_replaced)
    }

    fn plan_inputs(
        &self,
        requests: &[HistoryInput<'_>],
        catalog_replaced: bool,
    ) -> Result<LodViewHistoryPlan, CanvasRenderError> {
        if requests.len() > MAX_VIEWPORTS {
            return Err(invalid());
        }
        let mut usable = [false; MAX_VIEWPORTS];
        for (index, request) in requests.iter().enumerate() {
            usable[index] = !request.id.is_empty()
                && matches!(
                    request.profile,
                    RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game
                )
                && requests
                    .iter()
                    .filter(|other| other.id == request.id)
                    .count()
                    == 1;
        }
        let mut entries = if catalog_replaced {
            std::array::from_fn(|_| None)
        } else {
            self.entries.clone()
        };
        for entry in &mut entries {
            if entry.as_ref().is_some_and(|old| {
                !requests
                    .iter()
                    .zip(&usable)
                    .any(|(request, usable)| *usable && request.matches(old))
            }) {
                *entry = None;
            }
        }
        let mut next_token = self.next_token;
        let mut views = [HistoryViewToken::default(); MAX_VIEWPORTS];
        for (_, request) in requests
            .iter()
            .enumerate()
            .filter(|(index, _)| usable[*index])
        {
            let slot = if let Some(slot) = entries
                .iter()
                .position(|entry| entry.as_ref().is_some_and(|old| request.matches(old)))
            {
                slot
            } else {
                let slot = entries
                    .iter()
                    .position(Option::is_none)
                    .ok_or_else(invalid)?;
                next_token = next_token.checked_add(1).ok_or_else(invalid)?;
                entries[slot] = Some(ViewIdentity {
                    id: request.id.into(),
                    profile: request.profile,
                    cull_mask: request.cull_mask,
                    signature: request.signature,
                    token: next_token,
                });
                slot
            };
            views[request.output_slot] = HistoryViewToken {
                slot: slot as u32,
                token: entries[slot].as_ref().expect("纯计划已占视口槽").token,
            };
        }
        Ok(LodViewHistoryPlan {
            entries,
            next_token,
            views,
        })
    }

    /// 旧纯CPU合同保留入口；实际生产只消费一次解析的FrameViewsPlan。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        requests: &[crate::canvas::RenderCanvasRequest],
        catalog_replaced: bool,
        cull_mask: u32,
    ) -> Result<LodViewHistoryPlan, CanvasRenderError> {
        let inputs = requests
            .iter()
            .enumerate()
            .map(|(output_slot, request)| HistoryInput {
                output_slot,
                id: &request.id,
                profile: request.profile,
                cull_mask,
                signature: ViewSignature {
                    projection: [0; 4],
                    extent: [request.rect.width, request.rect.height],
                    projection_extent: [request.rect.width, request.rect.height],
                    cut_revision: 0,
                    inherited_camera: true,
                    interactions: request.profile != RenderCanvasProfile::Game,
                    visibility_distance: request
                        .view_camera
                        .and_then(|camera| camera.visibility_distance.max_distance())
                        .map_or(0, f32::to_bits),
                },
            })
            .collect::<Vec<_>>();
        self.plan_inputs(&inputs, catalog_replaced)
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn plan_views(
        &self,
        views: &FrameViewsPlan,
        catalog_replaced: bool,
        active: bool,
    ) -> Result<LodViewHistoryPlan, CanvasRenderError> {
        self.plan_active_views(views, catalog_replaced, &[active; MAX_VIEWPORTS])
    }
}

fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_lod_view_history".to_owned(),
        reason: "LOD视口历史身份容量已耗尽或请求超出实际视口上限",
    }
}
