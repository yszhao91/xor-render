//! 与原光学快照共用实际最强方向灯；程序需求不把质量开关当成活跃光源。
use super::SceneLighting;
use crate::{
    canvas_scene::{CanvasLightKind, CanvasSceneLight, CanvasSceneSnapshot},
    canvas_wgpu::scene::SceneRenderer,
};
impl SceneLighting {
    pub(super) fn directional_radiance(light: &CanvasSceneLight) -> [f32; 4] {
        // 照度沿现有 10 000 lx 标尺线性进入场景。曝光和 HDR 附件各自处理输出范围。
        let energy = (light.intensity / 10_000.0).max(0.0);
        let [r, g, b] = light.color.map(|c| (c.max(0.0) * energy).min(f32::MAX));
        [r, g, b, 0.0]
    }
    pub(super) fn selected_directional(scene: &CanvasSceneSnapshot) -> Option<&CanvasSceneLight> {
        scene
            .lights
            .iter()
            .filter(|light| {
                light.enabled && light.intensity > 0.0 && light.kind == CanvasLightKind::Directional
            })
            .max_by(|left, right| left.intensity.total_cmp(&right.intensity))
    }
    pub(in crate::canvas_wgpu::scene) fn has_directional_shadow(self) -> bool {
        self.directional_radiance[..3]
            .iter()
            .any(|value| *value > 0.0)
            && self.directional_shadow_caster_mask != 0
    }
}
impl SceneRenderer {
    /// 仅灯源脏时读取来源；暖帧直接借已提交光学摘要，默认灯沿原配置生效。
    pub(in crate::canvas_wgpu) fn author_directional_shadow_required(
        &self,
        source: &CanvasSceneSnapshot,
        changed: bool,
    ) -> bool {
        self.config.shadows_enabled()
            && if changed {
                if source.lights.is_empty() {
                    self.config.default_directional_light_when_empty
                } else {
                    SceneLighting::selected_directional(source).is_some_and(|light| {
                        SceneLighting::directional_radiance(light)[..3]
                            .iter()
                            .any(|value| *value > 0.0)
                            && light.shadow_caster_mask.bits() != 0
                    })
                }
            } else {
                self.lighting.has_directional_shadow()
            }
    }
}
