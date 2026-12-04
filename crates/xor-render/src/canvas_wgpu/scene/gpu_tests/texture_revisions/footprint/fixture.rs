//! 真实PNG/原normal mip过滤与普通资产入口；不另造normal统计或Shader答案。
use super::*;
pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        specular_aa: SpecularAaMode::TextureFootprint,
        material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(2),
        ..f::config()
    }
}
pub(super) fn input(revision: u64) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = data::input();
    replace(&mut assets, revision);
    for object in &mut scene.objects {
        object.material.inline_surface.emissive_color = [0.; 3];
        object.material.inline_surface.emissive_strength = 0.;
        object.material.inline_surface.metallic = 0.6;
        object.material.inline_surface.roughness = 0.2;
        object.material.inline_textures.emissive = None;
        object.material.inline_textures.normal = Some("revision-image".into());
    }
    let mut light = crate::canvas_scene::CanvasSceneLight::new(
        "footprint-key",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    light.direction = [-0.7, -0.2, -1.];
    light.intensity = 4000.;
    scene.lights.push(light);
    (scene, assets)
}
pub(super) fn replace(assets: &mut RenderAssetSnapshot, revision: u64) {
    let source = super::super::super::super::textures::normal_moment_test_assets(revision);
    assets.textures = source.textures;
    assets.normal_statistics = source.normal_statistics;
}
pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    f::renderer(ctx, scene, assets, config)
}
pub(super) fn reference(
    renderer: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    capture: &f::Capture,
    label: &str,
) {
    let mut fresh = self::renderer(ctx, scene, assets, config());
    io::equal(label, capture, &f::draw(&mut fresh, ctx));
    io::save(label, renderer, capture);
}
