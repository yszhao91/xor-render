//! 灯光及后处理示例适配；真实参数校验/运行仍归Renderer原Owner。
use super::*;
impl Demo {
    #[cfg(target_arch = "wasm32")]
    pub fn configure_lighting(
        &mut self,
        values: &[f32],
        enabled: bool,
        shadows: bool,
    ) -> Result<(), String> {
        let mut candidate = self.inputs.clone();
        candidate.configure_lighting(values, enabled, shadows)?;
        self.publish(candidate, self.config, self.helpers)
    }
    #[cfg(target_arch = "wasm32")]
    pub fn configure_post(
        &mut self,
        values: &[f32],
        operator: &str,
        enabled: bool,
    ) -> Result<(), String> {
        use xor_render::production::TonemapOperator;
        let [ev, threshold, knee, intensity]: [f32; 4] =
            values.try_into().map_err(|_| "后处理要求四个参数")?;
        let mut settings = self.renderer.post_process_settings();
        settings.exposure_ev = ev;
        settings.bloom.enabled = enabled;
        settings.bloom.threshold = threshold;
        settings.bloom.knee = knee;
        settings.bloom.intensity = intensity;
        settings.tonemap = match operator {
            "aces" => TonemapOperator::Aces,
            "reinhard" => TonemapOperator::Reinhard,
            _ => return Err("未知色调映射".into()),
        };
        self.renderer
            .set_post_process_settings(settings)
            .map_err(|error| error.to_string())?;
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    pub fn lighting_report(&self) -> serde_json::Value {
        let post = self.renderer.post_process_settings();
        let scene = self.renderer.scene_snapshot();
        serde_json::json!({"environment":scene.environment.mode,"lights":scene.lights,
            "intensity_contract":"Directional:lx/10000；Point/Spot:原相对强度/1000，尚非校准lm或cd",
            "post":{"exposure_ev":post.exposure_ev,"tonemap":format!("{:?}",post.tonemap),
            "bloom":{"enabled":post.bloom.enabled,"threshold":post.bloom.threshold,"knee":post.bloom.knee,"intensity":post.bloom.intensity}}})
    }
}
