//! 作者参数只改变下一帧配置；Uniform、附件、帧图和旧读者仍由原prepare/submit链拥有。
use super::SceneRenderer;
use crate::production::{PostProcessSettings, PostProcessSettingsError};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn post_process_settings(&self) -> PostProcessSettings {
        PostProcessSettings::from_config(self.config)
    }
    pub(in crate::canvas_wgpu) fn set_post_process_settings(
        &mut self,
        settings: PostProcessSettings,
    ) -> Result<bool, PostProcessSettingsError> {
        let settings = settings.validate()?;
        if settings == self.post_process_settings() {
            return Ok(false);
        }
        self.config.exposure_ev = settings.exposure_ev;
        self.config.tonemap = settings.tonemap;
        self.config.bloom = settings.bloom;
        Ok(true)
    }
}
