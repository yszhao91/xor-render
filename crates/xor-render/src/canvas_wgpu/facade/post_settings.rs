//! 可热更新的后处理公共入口，不重建Renderer或绕过原帧资源计划。
use super::WgpuCanvasRenderer;
use crate::production::{PostProcessSettings, PostProcessSettingsError};

impl WgpuCanvasRenderer {
    /// 当前作者请求；不表示其下一帧已经提交或GPU已经完成。
    pub fn post_process_settings(&self) -> PostProcessSettings {
        self.scene.post_process_settings()
    }
    /// 更新曝光/色调映射/Bloom。无效请求不修改原值；配置在下一次帧准备中消费。
    pub fn set_post_process_settings(
        &mut self,
        settings: PostProcessSettings,
    ) -> Result<bool, PostProcessSettingsError> {
        self.scene.set_post_process_settings(settings)
    }
}
