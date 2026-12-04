//! 共用原独立三角形和宿主输出，不新增renderer/替换FS。
use super::*;
pub(super) type Capture = super::super::scene_msaa::fixture::Capture;
pub(super) fn config(mode: Mode) -> ProductionRendererConfig {
    ProductionRendererConfig {
        debug_view: mode,
        gpu_visibility: false,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::tangent_probe::fixture([1.; 3], false, true, 1.);
    scene.lights.clear();
    scene.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
    let m = &mut scene.objects[0].material;
    m.inline_surface.base_color = [0.5, 0.75, 0.25, 1.];
    m.inline_surface.metallic = 0.8;
    m.inline_surface.roughness = 0.6;
    m.inline_surface.occlusion_strength = 0.75;
    m.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    m.inline_surface.alpha_cutoff = 0.5;
    m.inline_textures.base_color = Some("base".into());
    m.inline_textures.normal = Some("normal".into());
    m.inline_textures.metallic_roughness = Some("pbr".into());
    m.inline_textures.occlusion = Some("ao".into());
    let mut vertices = assets.meshes[0].vertices.to_vec();
    for v in &mut vertices {
        v.normal = [0., 0., 1.];
        v.tangent = [1., 0., 0., 1.];
    }
    assets.meshes[0].vertices = vertices.into();
    assets.textures = [
        ("base", true, [128, 64, 255, 255]),
        ("normal", false, [191, 128, 238, 255]),
        ("pbr", false, [255, 51, 153, 255]),
        ("ao", false, [51, 255, 255, 255]),
    ]
    .into_iter()
    .map(|(key, srgb, pixel)| RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        mip_provenance: None,
        cooked_bc7: None,
        mips: vec![RenderTextureMip {
            width: 1,
            height: 1,
            rgba8: pixel.to_vec().into(),
        }],
    })
    .collect();
    (scene, assets)
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    super::super::data_layers::fixture::renderer(context, scene, assets, config)
}
pub(super) fn requests(scene: &CanvasSceneSnapshot, mixed: bool) -> Vec<RenderCanvasRequest> {
    let mut first = RenderCanvasRequest {
        id: "e88-main".into(),
        profile: RenderCanvasProfile::Scene3D,
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: Default::default(),
        view_camera: scene.camera.map(|camera| crate::canvas::RenderViewCamera {
            camera,
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    };
    if !mixed {
        return vec![first];
    }
    first.rect = PhysicalCanvasRect::new(0, 0, 32, 64);
    let mut cad = first.clone();
    cad.id = "e88-cad".into();
    cad.profile = RenderCanvasProfile::Cad;
    cad.rect = PhysicalCanvasRect::new(32, 0, 32, 64);
    vec![first, cad]
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    mixed: bool,
) -> Result<super::super::scene_msaa::fixture::Pending, crate::canvas_wgpu::CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(
        renderer,
        context,
        [64, 64],
        &requests(scene, mixed),
        1,
        true,
        true,
    )
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    mixed: bool,
) -> Capture {
    encode(renderer, context, scene, mixed)
        .unwrap()
        .submit(context)
}
