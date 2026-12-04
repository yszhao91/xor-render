//! 世界源的统一发布；输入/输出使用显式框架，不猜测 f32 坐标属于哪一世界。
use crate::canvas::{CanvasPointerInput, RenderCanvasRequest};
use crate::canvas_scene::{CanvasInputOutcome, CanvasInteractionMode, CanvasSceneSnapshot};
use crate::canvas_wgpu::{views::ViewCamera, WgpuCanvasRenderer};
use crate::canvas_world::{CanvasWorldError, CanvasWorldFrame, CanvasWorldSceneSnapshot};
mod cancellations;
#[cfg(test)]
mod mode_tests;
mod publication;
#[cfg(test)]
mod publication_tests;
#[cfg(test)]
mod tests;
mod tracked;
pub use cancellations::CanvasWorldCancellation;

impl WgpuCanvasRenderer {
    /// 全部 f64 源转换成功后原子替换场景与世界原点。失败不变更修订/dirty/旧坐标。
    /// 宿主保留权威 f64 源；本接口不将局部交互自动写回作者文档。
    /// 这是冷全量发布，只在源或框架变化时调用；稳定帧复用已发布场景直接渲染。
    /// 框架变化后宿主须消费 take_world_cancellations 回滚旧预览，并重新绑定世界工作平面。
    /// 作者相机继承保留合法投影；同框架同作者相机的对象更新不重置交互导航。
    pub fn set_world_scene(
        &mut self,
        source: &CanvasWorldSceneSnapshot,
        frame: CanvasWorldFrame,
    ) -> Result<bool, CanvasWorldError> {
        let Some(publication) =
            self.plan_world_publication(source, frame, &self.asset_snapshot, false)?
        else {
            return Ok(false);
        };
        self.install_world_publication(publication);
        Ok(true)
    }

    /// 与当前场景同版的框架；输入/命令仍用局部域，宿主通过此框架回到 f64 世界。
    pub const fn world_frame(&self) -> CanvasWorldFrame {
        self.world_frame
    }

    /// 全部作者视图按当前世界框架预检后编码真实帧；输出保留同版框架。
    pub fn render_world_with_context_and_outputs<'a>(
        &mut self,
        context: &'a std::sync::Arc<xor_gpu::GpuContext>,
        target: crate::canvas_wgpu::WgpuCanvasTarget<'a>,
        requests: &[RenderCanvasRequest<f64>],
        consumer: &mut dyn crate::canvas_wgpu::WgpuCanvasOutputConsumer,
    ) -> Result<(), super::super::CanvasRenderError> {
        let local = self
            .world_frame
            .localize_requests(requests)
            .map_err(
                |error| super::super::CanvasRenderError::InvalidWorldCoordinates {
                    reason: error.to_string(),
                },
            )?;
        self.render_with_context_and_outputs(context, target, &local, consumer)
    }

    /// 世界视图输入使用与绘制相同局部相机；结果中的点须经 world_frame 返回作者世界。
    pub fn handle_world_view_pointer_inputs(
        &mut self,
        request: &mut RenderCanvasRequest<f64>,
        input: &[CanvasPointerInput],
    ) -> Result<CanvasInputOutcome, super::super::CanvasRenderError> {
        let mut local = self
            .world_frame
            .localize_requests(std::slice::from_ref(request))
            .map_err(
                |error| super::super::CanvasRenderError::InvalidWorldCoordinates {
                    reason: error.to_string(),
                },
            )?;
        let outcome = self.handle_view_pointer_inputs(&mut local[0], input)?;
        write_back_camera(
            self.world_frame,
            request,
            local[0].view_camera,
            outcome.camera_changed,
        )?;
        Ok(outcome)
    }

    /// 将宿主世界工作平面转换到当前渲染域；法线不平移，有限非零方向稳定归一。
    /// 任何位置/法线错误在交互模式变更前拒绝，不发布不可投影的工作平面。
    pub fn set_world_workplane(
        &mut self,
        origin: [f64; 3],
        normal: [f32; 3],
        select: bool,
    ) -> Result<bool, CanvasWorldError> {
        let mode = prepare_world_workplane(self.world_frame, origin, normal, select)?;
        Ok(self.set_interaction_mode(mode))
    }
}

struct PreparedWorldScene {
    scene: CanvasSceneSnapshot,
    camera: Option<ViewCamera>,
    rebased: bool,
}

/// 位置整批转换与实际投影/逆投影验证均为纯阶段；失败不能触发取消、修订或dirty。
fn prepare_world_scene(
    source: &CanvasWorldSceneSnapshot,
    frame: CanvasWorldFrame,
    current_frame: CanvasWorldFrame,
    current_scene: &CanvasSceneSnapshot,
    world_source_active: bool,
) -> Result<Option<PreparedWorldScene>, CanvasWorldError> {
    let scene = frame.localize(source)?;
    let camera = scene
        .camera
        .map(|source| ViewCamera::from_scene(source, [1, 1]))
        .transpose()
        .map_err(|error| match error {
            super::super::CanvasRenderError::InvalidCanvasView { reason, .. } => {
                CanvasWorldError::InvalidCamera(reason)
            }
            _ => CanvasWorldError::InvalidCamera("作者相机解析失败"),
        })?;
    // 精度预算只改变准入/输出元数据；只有原点平移才退休局部交互和GPU历史。
    let rebased = current_frame.origin() != frame.origin();
    if world_source_active && current_frame == frame && current_scene == &scene {
        return Ok(None);
    }
    let replace_camera = !world_source_active || rebased || current_scene.camera != scene.camera;
    Ok(Some(PreparedWorldScene {
        scene,
        camera: camera.filter(|_| replace_camera),
        rebased,
    }))
}

fn prepare_world_workplane(
    frame: CanvasWorldFrame,
    origin: [f64; 3],
    normal: [f32; 3],
    select: bool,
) -> Result<CanvasInteractionMode, CanvasWorldError> {
    let origin = frame.local_position(origin)?;
    if !normal.into_iter().all(f32::is_finite) {
        return Err(CanvasWorldError::InvalidWorkplane("法线必须有限且非零"));
    }
    // 任意有限f32方向在f64中求长度，避免极大平方溢出、极小平方下溢。
    // 只改法线尺度，不改变世界平面；后续旧f32拾取域接收可安全归一的单位方向。
    let length = normal
        .into_iter()
        .map(|v| f64::from(v).powi(2))
        .sum::<f64>()
        .sqrt();
    if length == 0.0 {
        return Err(CanvasWorldError::InvalidWorkplane("法线必须有限且非零"));
    }
    let normal = normal.map(|v| (f64::from(v) / length) as f32);
    Ok(if select {
        CanvasInteractionMode::SelectOnWorkplane { origin, normal }
    } else {
        CanvasInteractionMode::Workplane { origin, normal }
    })
}

fn world_error(error: CanvasWorldError) -> super::super::CanvasRenderError {
    super::super::CanvasRenderError::InvalidWorldCoordinates {
        reason: error.to_string(),
    }
}

/// 没有实际导航时保留作者 f64 bits；所有坐标转换成功后才发布一份完整相机。
fn write_back_camera(
    frame: CanvasWorldFrame,
    request: &mut RenderCanvasRequest<f64>,
    local: Option<crate::canvas::RenderViewCamera>,
    changed: bool,
) -> Result<(), super::super::CanvasRenderError> {
    if let Some(view) = local.filter(|_| changed) {
        let position = frame
            .world_position(view.camera.position)
            .map_err(world_error)?;
        let target = view
            .camera
            .target
            .map(|point| frame.world_position(point))
            .transpose()
            .map_err(world_error)?;
        request.view_camera = Some(crate::canvas::RenderViewCamera {
            camera: view.camera.with_coordinates(position, target),
            cut_revision: view.cut_revision,
            visibility_distance: view.visibility_distance,
        });
    }
    Ok(())
}
