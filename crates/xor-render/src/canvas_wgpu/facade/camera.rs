//! 单视口兼容相机入口；显式视图使用带request的独立接口。
use super::*;
impl WgpuCanvasRenderer {
    /// 读取当前真实 OrbitCamera 状态，供宿主捕获命名视图。
    pub fn camera_state(&self) -> CanvasSceneCamera {
        CanvasSceneCamera {
            cull_mask: self.scene_snapshot.camera.map_or_else(
                crate::canvas_scene::CanvasLayerMask::default_camera,
                |camera| camera.cull_mask,
            ),
            ..self.camera.scene_camera()
        }
    }

    /// 将世界坐标投影到 Canvas 的 0..1 归一化坐标，供屏幕空间标注使用。
    pub fn project_world(&self, world: [f32; 3], aspect_ratio: f32) -> Option<[f32; 2]> {
        self.camera.project_world(world, aspect_ratio)
    }

    /// 执行焦点/全景相机命令；命令使用场景快照而非编辑器实体实现。
    pub fn apply_camera_command(&mut self, command: &CanvasCameraCommand) -> bool {
        match command {
            // 缺少实际request尺寸不能执行像素/视场导航；显式view入口拥有该合同。
            CanvasCameraCommand::Navigate(_) => false,
            CanvasCameraCommand::FocusObject(id) => framing::focus(
                &mut self.camera,
                &self.scene_snapshot,
                &self.asset_snapshot,
                Some(std::slice::from_ref(id)),
            ),
            CanvasCameraCommand::FocusObjects(ids) => framing::focus(
                &mut self.camera,
                &self.scene_snapshot,
                &self.asset_snapshot,
                Some(ids),
            ),
            CanvasCameraCommand::FrameAll => framing::focus(
                &mut self.camera,
                &self.scene_snapshot,
                &self.asset_snapshot,
                None,
            ),
            CanvasCameraCommand::StandardView(view) => self.camera.standard_view(*view),
            CanvasCameraCommand::FitStandardView(view) => {
                self.apply_camera_command(&CanvasCameraCommand::FrameAll)
                    && self.camera.standard_view(*view)
            }
            CanvasCameraCommand::SetView(camera) => {
                self.camera.apply_scene_camera(*camera);
                // 可见层属于权威快照；轨道相机只保存数学状态，不另建mask缓存。
                self.scene_snapshot.camera = Some(*camera);
                true
            }
        }
    }

    /// 将 Canvas 归一化输入解释为相机、拾取与 Gizmo 交互。
    pub fn handle_pointer_inputs(
        &mut self,
        inputs: &[CanvasPointerInput],
        aspect_ratio: f32,
    ) -> CanvasInputOutcome {
        self.interaction.handle_inputs(
            &mut self.camera,
            &self.scene_snapshot,
            self.gizmo_mode,
            self.interaction_mode,
            inputs,
            aspect_ratio,
        )
    }
}
