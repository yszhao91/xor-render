//! 发布/冷Runtime严格检查探针引用；GUI的候选保旧由真实Renderer另行负责。
use super::{invalid, RenderSceneAssetsError};
use crate::{canvas_scene::CanvasSceneSnapshot, production::RenderAssetSnapshot};

pub(super) fn validate(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> Result<(), RenderSceneAssetsError> {
    crate::canvas_scene::validate_reflection_probe_directory(&scene.reflection_probes)
        .map_err(|error| invalid("反射探针目录", "", error))?;
    for probe in scene.reflection_probes.iter().filter(|p| p.enabled) {
        let key = probe.asset_key.as_ref().expect("目录验证已要求启用项引用");
        if !assets
            .environments
            .iter()
            .any(|asset| asset.asset_key() == key)
        {
            return Err(invalid(
                "反射探针引用",
                &probe.id,
                format!("HDR资产不存在：{}:{}", key.namespace, key.key),
            ));
        }
    }
    Ok(())
}
