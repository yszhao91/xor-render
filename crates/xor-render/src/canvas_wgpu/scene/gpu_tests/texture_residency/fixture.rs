//! 同closed Context、实际主图/Shadow；reference资源始终为完整原作者纹理。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
pub(super) use super::reference::reference;
use super::*;
pub(super) const EXTENT: [u32; 2] = [64, 64];

pub(super) fn context(attributes: bool) -> Arc<GpuContext> {
    let context = super::super::data_layers::fixture::context(attributes);
    eprintln!(
        "E52 actual adapter={:?} features={:?} limits={:?} attributes={attributes}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits()
    );
    context
}
pub(super) fn config(policy: MaterialTextureResidencyPolicy) -> ProductionRendererConfig {
    ProductionRendererConfig {
        material_texture_residency: policy,
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_spatial_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    super::super::data_layers::fixture::renderer(context, scene, assets, config)
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    visible: bool,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let requests = [RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e52-sampling".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: None,
    }];
    super::super::scene_msaa::fixture::encode(
        renderer,
        context,
        EXTENT,
        if visible { &requests } else { &[] },
        1,
        true,
        visible,
    )
}
pub(super) fn draw(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) -> Capture {
    encode(renderer, context, true).unwrap().submit(context)
}
pub(super) fn equal(label: &str, actual: &Capture, reference: &Capture) {
    super::super::data_layers::fixture::equal(label, actual, reference);
}
pub(super) fn save(label: &str, renderer: &WgpuCanvasRenderer, capture: &Capture) {
    super::super::data_layers::fixture::save(label, renderer, capture);
}
pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}

/// first用公开作者mip尺寸独立求值，不从实际tail缓存/plan拷贝答案。
pub(super) fn firsts(assets: &RenderAssetSnapshot, max: u32) -> [u32; 5] {
    std::array::from_fn(|slot| {
        assets.textures[slot]
            .mips
            .iter()
            .position(|mip| mip.width.max(mip.height) <= max)
            .unwrap() as u32
    })
}
