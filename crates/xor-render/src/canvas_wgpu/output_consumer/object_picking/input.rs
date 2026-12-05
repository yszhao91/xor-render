//! 只延后通用单击；相机、Gizmo、框选和精密CAD事务继续即时原桥。
use super::*;
use crate::canvas::{CanvasPointerButton, CanvasPointerPhase};

impl CanvasObjectPickQueue {
    /// 保留即时导航/工具事务，只延后可被实际整数ID解释的对象单击。
    pub fn defer_selection(
        &mut self,
        renderer: &WgpuCanvasRenderer,
        view: &RenderCanvasRequest,
        inputs: &[CanvasPointerInput],
        outcome: &mut CanvasInputOutcome,
    ) {
        self.invalidate_inputs(inputs);
        if !outcome.selection_requested && outcome.double_clicked_object_id.is_none() {
            return;
        }
        if outcome.selection_volume_rays.is_some() || outcome.selection_workplane_quad.is_some() {
            self.reset();
            return;
        }
        let Some(click) = inputs.iter().rev().find(|input| {
            matches!(
                input.phase,
                CanvasPointerPhase::Click
                    | CanvasPointerPhase::DoubleClick
                    | CanvasPointerPhase::Up
            ) && input.button == Some(CanvasPointerButton::Left)
        }) else {
            return;
        };
        let unsupported = self.unavailable.or_else(|| {
            outcome
                .picked_object_id
                .as_deref()
                .filter(|id| admission::unsupported_object(renderer, id))
                .map(|_| "Blend/精确轨迹/无GPU几何对象沿原光线语义")
        });
        if let Some(reason) = unsupported {
            self.reset();
            self.last_route = Some(CanvasObjectPickRoute::CpuFallback(reason));
            eprintln!("对象拾取CPU回退：{reason}");
            return;
        }
        let Some(pixel) = pixel(view, [click.normalized_x, click.normalized_y]) else {
            self.reset();
            return;
        };
        self.sequence = self.sequence.checked_add(1).expect("对象拾取输入序号溢出");
        let cpu = selection_only(outcome);
        self.latest = Some(Request {
            sequence: self.sequence,
            view: view.clone(),
            camera: completion::camera(renderer, view),
            scene_revision: renderer.scene_revision(),
            pixel,
            cpu,
            double_click: click.phase == CanvasPointerPhase::DoubleClick,
        });
        outcome.selection_requested = false;
        outcome.picked_object_id = None;
        outcome.picked_object_ids.clear();
        outcome.double_clicked_object_id = None;
        outcome.picked_world_position = None;
    }

    /// 仅身份目录专属准入拒绝撤销可选查询；联合程序/附件额度及主图错误继续原恢复。
    /// 绝不在半失败encoder内重新编码，也不把CPU选择交付当Presented。
    pub fn reject_frame(
        &mut self,
        renderer: &WgpuCanvasRenderer,
        views: &[RenderCanvasRequest],
        error: &crate::canvas_wgpu::CanvasRenderError,
    ) -> Option<CanvasObjectPickResult> {
        if !self.requested_this_frame || !optional_id_rejection(error) {
            self.poll();
            return None;
        }
        let sequence = self.sequence;
        let request = self
            .encoded
            .take()
            .map(|value| value.request)
            .or_else(|| self.latest.take())
            .or_else(|| self.in_flight.as_ref().map(|flight| flight.request.clone()));
        self.unavailable = Some("可选对象ID输出被实际帧准入拒绝");
        self.reset();
        request
            .filter(|request| {
                request.sequence == sequence
                    && request.scene_revision == renderer.scene_revision()
                    && completion::matches_request(renderer, request, views)
            })
            .map(|request| CanvasObjectPickResult {
                outcome: request.cpu,
                route: CanvasObjectPickRoute::CpuFallback("可选对象ID输出被实际帧准入拒绝"),
            })
    }
}

// 这些资源名只由身份目录的容量/VS Storage/独立reserve入口产生。
// 通用SceneProgramBudget/布局/附件错误没有ID归因证据，必须继续原主图失败处理。
pub(super) fn optional_id_rejection(error: &crate::canvas_wgpu::CanvasRenderError) -> bool {
    use crate::canvas_wgpu::CanvasRenderError;
    matches!(
        error,
        CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "共享对象来源身份Buffer" | "共享对象身份VS Storage绑定数",
            ..
        } | CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件与共享身份目录",
            ..
        }
    )
}

pub(super) fn pixel(view: &RenderCanvasRequest, uv: [f32; 2]) -> Option<[u32; 2]> {
    if view.rect.width == 0
        || view.rect.height == 0
        || uv
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
    {
        return None;
    }
    Some([
        view.rect.x.checked_add(
            ((f64::from(uv[0]) * f64::from(view.rect.width)).floor() as u32)
                .min(view.rect.width - 1),
        )?,
        view.rect.y.checked_add(
            ((f64::from(uv[1]) * f64::from(view.rect.height)).floor() as u32)
                .min(view.rect.height - 1),
        )?,
    ])
}

/// GPU完成的选择只更新原选择字段，不重复交付上一帧的相机/拖动事务。
pub fn merge_object_pick_selection(target: &mut CanvasInputOutcome, source: CanvasInputOutcome) {
    target.selection_requested = source.selection_requested;
    target.pointer_pixel_context = source.pointer_pixel_context;
    target.picked_object_id = source.picked_object_id;
    target.pointer_surface_blocked_reason = source.pointer_surface_blocked_reason;
    target.picked_object_ids = source.picked_object_ids;
    target.double_clicked_object_id = source.double_clicked_object_id;
    target.picked_world_position = source.picked_world_position;
    target.selection_additive = source.selection_additive;
    target.selection_ray = source.selection_ray;
    target.selection_tolerance_ray = source.selection_tolerance_ray;
    target.selection_workplane_point = source.selection_workplane_point;
    target.selection_workplane_tolerance = source.selection_workplane_tolerance;
}

fn selection_only(source: &CanvasInputOutcome) -> CanvasInputOutcome {
    let mut target = CanvasInputOutcome::default();
    merge_object_pick_selection(&mut target, source.clone());
    target
}
