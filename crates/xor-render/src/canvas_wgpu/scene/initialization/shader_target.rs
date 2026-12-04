//! 只初始化同设备的不可变Shader目标，不改变已建立的作者PSO资格。
use super::super::SceneRenderer;

impl SceneRenderer {
    /// 仅构造期记录同Device的目标；不能修改已进入实际作者PSO的资格。
    pub(in crate::canvas_wgpu) fn install_shader_target(
        &mut self,
        target: xor_xsl::shader_module::ShaderModuleTarget,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        if self.pipelines.shader_target.is_some() {
            return Err(
                crate::canvas_wgpu::CanvasRenderError::ProgramPreparationFailed {
                    stage: "renderer shader target",
                    reason: "同设备Shader目标只能初始化一次".into(),
                },
            );
        }
        self.pipelines.shader_target = Some(target);
        Ok(())
    }
}
