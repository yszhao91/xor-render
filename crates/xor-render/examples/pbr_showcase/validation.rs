//! 真实资产、环境与展示相机的前置准入；不创建GPU或更改展示内容。
use super::runner::ShowcaseInput;
use std::collections::HashSet;
use xor_render::{
    canvas_scene::EnvironmentMode,
    production::{validate_render_scene_assets, EnvironmentUpdatePolicy, RuntimeRenderOptions},
};
pub(super) fn validate_input(input: &ShowcaseInput) -> Result<(), String> {
    RuntimeRenderOptions::new(input.config).map_err(|e| e.to_string())?;
    // 现包格式的几何/五槽预检不接收HDR域；副本仅用于验证，绝不能交给实际renderer。
    // 资产浅clone保留图片Arc；原HDR场景/载荷继续由生产设备和环境计划严格准入。
    let mut package_scene = input.scene.clone();
    let mut package_assets = input.assets.clone();
    package_scene.environment = Default::default();
    package_assets.environments.clear();
    validate_render_scene_assets(&package_scene, &package_assets).map_err(|e| e.to_string())?;
    let environment = input
        .scene
        .environment
        .validate()
        .map_err(|e| e.to_string())?;
    let selected = environment
        .asset_key
        .as_ref()
        .ok_or("PBR展示缺少HDR环境资产key")?;
    if !input
        .assets
        .environments
        .iter()
        .any(|asset| asset.asset_key() == selected)
    {
        return Err("PBR展示所选HDR环境资产不在原资产目录中".into());
    }
    if input.scene.environment.mode != EnvironmentMode::HdrIbl
        || input.config.environment_update_policy != EnvironmentUpdatePolicy::Immediate
        || !input.config.gpu_environment_ibl
    {
        return Err("PBR展示要求实际HdrIbl环境与Immediate生成策略".into());
    }
    if !(1..=16).contains(&input.views.len()) {
        return Err("展示相机数量必须在1..=16内".into());
    }
    let mut names = HashSet::new();
    for view in &input.views {
        if view.label.is_empty()
            || view.label.len() > 64
            || !view
                .label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || !names.insert(&view.label)
        {
            return Err("相机标签必须唯一且仅含不超过64字节的字母、数字、横线或下划线".into());
        }
    }
    Ok(())
}
