//! 所有显式查询借目标request；不以首个Canvas或全局Orbit猜测相机。
use super::*;
impl WgpuCanvasRenderer {
    pub(super) fn request_camera(
        &self,
        request: &RenderCanvasRequest,
    ) -> Result<ViewCamera, CanvasRenderError> {
        let extent = [request.rect.width, request.rect.height];
        if let Some(source) = request.view_camera {
            ViewCamera::from_scene(source.camera, extent)
                .map_err(|error| with_view_id(error, &request.id))
        } else {
            ViewCamera::from_orbit(&self.camera, extent)
        }
    }
    /// 读取指定view的完整相机，供保存、捕获和无障碍查询复用。
    pub fn view_camera_state(
        &self,
        request: &RenderCanvasRequest,
    ) -> Result<CanvasSceneCamera, CanvasRenderError> {
        self.request_camera(request)?;
        Ok(request
            .view_camera
            .map_or_else(|| self.camera_state(), |source| source.camera))
    }
    /// 原request归一化投影；局部裁剪在帧计划中保持原像素不变。
    pub fn project_view_world(
        &self,
        request: &RenderCanvasRequest,
        world: [f32; 3],
    ) -> Result<Option<[f32; 2]>, CanvasRenderError> {
        Ok(self.request_camera(request)?.project_world(world))
    }
    /// 与原XY投影同源的WebGPU NDC深度；不是线性世界距离。
    pub fn project_view_world_with_depth(
        &self,
        request: &RenderCanvasRequest,
        world: [f32; 3],
    ) -> Result<Option<[f32; 3]>, CanvasRenderError> {
        Ok(self.request_camera(request)?.project_world_depth(world))
    }
    /// 原同次VP/NDC与clip.w见证；用于有限线段的透视正确参数，还原不改变作者点。
    pub fn project_view_world_with_depth_weight(
        &self,
        request: &RenderCanvasRequest,
        world: [f32; 3],
    ) -> Result<Option<([f32; 3], f32)>, CanvasRenderError> {
        Ok(self
            .request_camera(request)?
            .project_world_depth_weight(world))
    }
    /// 只反投影同view内的有限[归一化X,Y,Reverse-Z深度]；不夹裁剪范围。
    pub fn unproject_view_point(
        &self,
        request: &RenderCanvasRequest,
        point: [f32; 3],
    ) -> Result<Option<[f32; 3]>, CanvasRenderError> {
        Ok(self.request_camera(request)?.unproject_world(point))
    }
    /// 指定视口的只读相机射线与可见粗目标；不改变选择集或任何输入手势状态。
    /// 使用与原点击相同的mask与拾取实现，领域可借此精化模型面或准备临时工作平面。
    pub fn query_view_pointer_target(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        self.query_view_pointer_target_in_scene(request, pointer, &self.scene_snapshot)
    }
    /// 借用宿主最新CPU快照进行同一视口查询；不安装场景、不改变GPU修订或输入手势。
    /// 作者在同批输入间提交后可换代查询来源，仍复用唯一pointer_target遍历。
    pub fn query_view_pointer_target_in_scene(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
        scene: &CanvasSceneSnapshot,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        let camera = self.request_camera(request)?;
        if request.profile == RenderCanvasProfile::Game
            || pointer
                .iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Ok(CanvasInputOutcome::default());
        }
        Ok(super::super::interaction::pointer_target(
            camera,
            scene,
            pointer,
            request.rect.width as f32 / request.rect.height as f32,
        ))
    }
    /// 最近真实可见Surface查询；只读且与普通控点/曲线选择优先级隔离。
    /// 必须先消费pointer_surface_blocked_reason，再将owner交领域精化/写入准入。
    /// 只覆盖原可见Surface几何；不支持的线资源/形变/额外几何目录明确Blocked。
    pub fn query_view_front_surface_target(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        if request.profile == RenderCanvasProfile::Game
            || pointer
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: request.id.clone(),
                reason: "Surface查询需要真实可交互view及有限屏幕坐标",
            });
        }
        Ok(super::super::interaction::front_surface_target(
            self.request_camera(request)?,
            scene.unwrap_or(&self.scene_snapshot),
            pointer,
            request.rect.width as f32 / request.rect.height as f32,
        ))
    }
    /// 借真实像素单位进行原只读查询；元数据不证明子拓扑或遮挡已支持。
    /// 宿主仍须保证同一事件的scale与request，旧无元数据API保持原合同。
    pub fn query_view_pointer_target_with_pixel_context(
        &self,
        request: &RenderCanvasRequest,
        context: &crate::canvas_scene::CanvasPixelQueryContext,
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        if !context.matches_view(request) || request.profile == RenderCanvasProfile::Game {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: request.id.clone(),
                reason: "像素输入必须匹配可交互目标view与物理rect",
            });
        }
        let camera = self.request_camera(request)?;
        Ok(
            super::super::interaction::pointer_target_with_pixel_context(
                camera,
                scene.unwrap_or(&self.scene_snapshot),
                context,
            ),
        )
    }
    /// 借当前权威快照和原唯一eligibility判断目标资格；不作射线或AABB命中证明。
    pub fn query_view_object_selection_eligible(
        &self,
        request: &RenderCanvasRequest,
        object_id: &str,
    ) -> Result<bool, CanvasRenderError> {
        self.query_view_object_selection_eligible_in_scene(request, object_id, None)
    }
    /// 原唯一资格核借同批作者Changed后的CPU快照；无额外mask/readonly政策。
    pub fn query_view_object_selection_eligible_in_scene(
        &self,
        request: &RenderCanvasRequest,
        object_id: &str,
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<bool, CanvasRenderError> {
        if request.profile == RenderCanvasProfile::Game {
            return Ok(false);
        }
        Ok(super::super::interaction::target_eligible(
            scene.unwrap_or(&self.scene_snapshot),
            object_id,
            self.request_camera(request)?.mask(),
        ))
    }
    /// 原可见/层/角色核，专供原生Line识别只读阻挡；true不代表可选择或可编辑。
    pub fn query_view_object_geometry_eligible_in_scene(
        &self,
        request: &RenderCanvasRequest,
        object_id: &str,
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<bool, CanvasRenderError> {
        if request.profile == RenderCanvasProfile::Game {
            return Ok(false);
        }
        Ok(super::super::interaction::target_geometry_eligible(
            scene.unwrap_or(&self.scene_snapshot),
            object_id,
            self.request_camera(request)?.mask(),
        ))
    }
    /// 指定view下的实际可点击位置，采用同view的可见层与遮挡拾取。
    pub fn project_view_interaction_target(
        &self,
        request: &RenderCanvasRequest,
        object_id: &str,
    ) -> Result<Option<[f32; 2]>, CanvasRenderError> {
        if request.profile == RenderCanvasProfile::Game {
            return Ok(None);
        }
        if request.view_camera.is_none() {
            return Ok(self.project_interaction_target(
                object_id,
                request.rect.width as f32 / request.rect.height.max(1) as f32,
            ));
        }
        Ok(super::super::interaction::semantic_target_position(
            self.request_camera(request)?,
            &self.scene_snapshot,
            object_id,
            request.rect.width as f32 / request.rect.height as f32,
        ))
    }
    /// 覆盖层工作平面使用目标view的同一射线数学。
    pub fn project_view_interaction_workplane(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
    ) -> Result<Option<[f32; 3]>, CanvasRenderError> {
        self.request_camera(request)?;
        Ok(match self.interaction_mode {
            CanvasInteractionMode::Workplane { origin, normal }
            | CanvasInteractionMode::SelectOnWorkplane { origin, normal } => {
                self.project_view_workplane(request, pointer, origin, normal)?
            }
            CanvasInteractionMode::Navigate => None,
        })
    }

    /// 使用目标视口的原射线数学投影到显式临时工作平面，不改全局交互模式。
    /// 轴向拖动等UI手势由调用方提供平面，几何语义与约束仍归领域宿主。
    pub fn project_view_workplane(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
        origin: [f32; 3],
        normal: [f32; 3],
    ) -> Result<Option<[f32; 3]>, CanvasRenderError> {
        Ok(super::super::interaction::project_workplane(
            self.request_camera(request)?,
            pointer,
            request.rect.width as f32 / request.rect.height as f32,
            origin,
            normal,
        ))
    }
}
