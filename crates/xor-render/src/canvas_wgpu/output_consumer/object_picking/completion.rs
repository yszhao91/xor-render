//! 提交成功才开始map；每次完成按当前实际输出与作者输入再次验证。
use super::*;
use std::sync::mpsc::{self, TryRecvError};

impl CanvasObjectPickQueue {
    /// submitted必须来自包含本consumer的实际宿主提交成功，不能使用编码成功代替。
    pub fn finish_frame(
        &mut self,
        submitted: bool,
        renderer: &WgpuCanvasRenderer,
        views: &[RenderCanvasRequest],
        extent: [u32; 2],
    ) -> Option<CanvasObjectPickResult> {
        self.requested_this_frame = false;
        self.last_output_submitted = submitted && self.current.is_some();
        if let Some(encoded) = self.encoded.take() {
            if submitted {
                let (sender, result) = mpsc::sync_channel(1);
                encoded.query.read_async(move |value| {
                    let _ = sender.try_send(value);
                });
                self.in_flight = Some(InFlight {
                    request: encoded.request,
                    metadata: encoded.metadata,
                    device: encoded.device,
                    result,
                });
            } else if encoded.request.sequence == self.sequence && self.latest.is_none() {
                self.latest = Some(encoded.request);
            }
        }
        let fallback = if submitted && self.in_flight.is_none() {
            self.latest.take()
        } else {
            None
        };
        if let Some(request) = fallback {
            if request.sequence != self.sequence
                || request.scene_revision != renderer.scene_revision()
                || !matches_request(renderer, &request, views)
            {
                return None;
            }
            let route = CanvasObjectPickRoute::CpuFallback("本帧无可查询对象ID输出或像素已被裁剪");
            self.last_route = Some(route);
            return Some(CanvasObjectPickResult {
                outcome: request.cpu,
                route,
            });
        }
        let flight = self.in_flight.as_ref()?;
        // 恢复后的新Device不能代替旧Device驱动旧回调；Poll不阻塞或另行提交。
        let _ = flight.device.poll(wgpu::PollType::Poll);
        if !submitted {
            return None;
        }
        let result = match flight.result.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(CanvasObjectIdQueryError::MappingFailed(
                "回读通道已关闭".into(),
            )),
        };
        let flight = self.in_flight.take().expect("已检查在途查询");
        let request = flight.request;
        if request.sequence != self.sequence
            || request.scene_revision != renderer.scene_revision()
            || !matches_request(renderer, &request, views)
        {
            return None;
        }
        let current = self.current.as_ref()?;
        if !same_output(&flight.metadata, current, extent) {
            return None;
        }
        let mut outcome = request.cpu;
        let route = match result {
            Ok(hit) => {
                if !same_output(&hit.metadata, current, extent) {
                    return None;
                }
                if let Some(id) = hit.object_id.as_deref() {
                    let object = renderer
                        .object_indices
                        .get(id)
                        .and_then(|index| renderer.scene_snapshot.objects.get(*index));
                    if let Some(reason) = selection_block_reason(object) {
                        // 最近真实Surface不可写不是空白，也不能沿旧CPU候选穿透前景。
                        block_selection(&mut outcome, reason);
                        let route = CanvasObjectPickRoute::Gpu;
                        self.last_route = Some(route);
                        return Some(CanvasObjectPickResult { outcome, route });
                    }
                }
                outcome.pointer_surface_blocked_reason = None;
                outcome.picked_object_id.clone_from(&hit.object_id);
                outcome.picked_object_ids = hit.object_id.iter().cloned().collect();
                outcome.double_clicked_object_id =
                    request.double_click.then_some(hit.object_id).flatten();
                // CPU射线交点不保证属于GPU最近表面，不能冒充本次真实几何点。
                outcome.picked_world_position = None;
                outcome.selection_requested = true;
                CanvasObjectPickRoute::Gpu
            }
            Err(CanvasObjectIdQueryError::InvalidToken(_)) => {
                // GPU身份目录不一致不能降级为旧CPU选择；保留明确拒绝原因。
                block_selection(
                    &mut outcome,
                    "GPU最近对象令牌不属于复制时来源目录，拒绝选择",
                );
                CanvasObjectPickRoute::Gpu
            }
            Err(error) => {
                eprintln!("对象ID异步查询失败，沿原光线回退：{error}");
                CanvasObjectPickRoute::CpuFallback("异步对象ID回读失败")
            }
        };
        self.last_route = Some(route);
        Some(CanvasObjectPickResult { outcome, route })
    }
}

fn selection_block_reason(
    object: Option<&crate::canvas_scene::CanvasSceneObject>,
) -> Option<&'static str> {
    let Some(object) = object else {
        return Some("GPU最近对象身份不属于当前场景，拒绝选择");
    };
    if !object.visible || !object.renderable {
        return Some("GPU最近对象与当前Surface状态不一致，拒绝选择");
    }
    (!object.interaction_role.allows_picking() || !object.selectable)
        .then_some("GPU最近Surface不可编辑，禁止穿过前景")
}

fn block_selection(outcome: &mut CanvasInputOutcome, reason: &'static str) {
    *outcome = CanvasInputOutcome {
        pointer_pixel_context: outcome.pointer_pixel_context.take(),
        pointer_surface_blocked_reason: Some(reason.into()),
        ..Default::default()
    };
}

#[cfg(test)]
mod tests;

pub(super) fn same_view(current: &RenderCanvasRequest, old: &RenderCanvasRequest) -> bool {
    current.id == old.id
        && current.rect == old.rect
        && current.profile == old.profile
        && current.view_camera == old.view_camera
}
pub(super) fn camera(
    renderer: &WgpuCanvasRenderer,
    view: &RenderCanvasRequest,
) -> crate::canvas_scene::CanvasSceneCamera {
    view.view_camera
        .as_ref()
        .map_or_else(|| renderer.camera_state(), |view| view.camera)
}
pub(super) fn matches_request(
    renderer: &WgpuCanvasRenderer,
    request: &Request,
    views: &[RenderCanvasRequest],
) -> bool {
    views
        .iter()
        .any(|view| same_view(view, &request.view) && camera(renderer, view) == request.camera)
}
pub(super) fn same_output(
    old: &CanvasSurfaceOutputMetadata,
    current: &CanvasSurfaceOutputMetadata,
    extent: [u32; 2],
) -> bool {
    old.view_id == current.view_id
        && old.scene_revision == current.scene_revision
        && old.identity_generation == current.identity_generation
        && old.rect == current.rect
        && old.target_extent == extent
        && current.target_extent == extent
        && old.projection_extent == current.projection_extent
        // TAA相位会改变raster逆矩阵；作者相机/cut已由matches_request严格核对。
        // 旧像素只解码作者id，不借该矩阵重建新帧位置。
        && old.world_frame == current.world_frame
        && old.frame_index <= current.frame_index
}
