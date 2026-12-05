//! 编辑预览与运行时发布同一环境增量；一个持续的错误只通知一次，恢复后重新武装。
use super::{CanvasSceneChangeLog, CanvasSceneEnvironmentUpdate};
use crate::canvas_scene::CanvasSceneSnapshot;
impl CanvasSceneChangeLog {
    pub fn sync_weather(
        &mut self,
        scene: &mut CanvasSceneSnapshot,
        seconds: f64,
    ) -> Result<(), &'static str> {
        match scene.resolve_weather(seconds) {
            Ok(changed) => {
                self.weather_error = None;
                if changed {
                    self.record_environment(CanvasSceneEnvironmentUpdate {
                        environment: scene.environment.clone(),
                    })
                }
                Ok(())
            }
            Err(err) if self.weather_error == Some(err) => Ok(()),
            Err(err) => {
                self.weather_error = Some(err);
                Err(err)
            }
        }
    }
}
