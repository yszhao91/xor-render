//! 仅装配原场景/光源/纹理与真实Renderer；参考材质不再绑定两张Spec纹理。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
pub(super) struct Fixture {
    pub actual: CanvasSceneSnapshot,
    pub reference: CanvasSceneSnapshot,
    pub assets: RenderAssetSnapshot,
    pub cases: Vec<cases::Case>,
}
pub(super) fn input(cases: Vec<cases::Case>, ibl: bool) -> Fixture {
    let (mut actual, mut assets) = base::scene_assets();
    actual.environment.mode = EnvironmentMode::Disabled;
    let original = actual.objects[0].clone();
    actual.objects.clear();
    assets.textures.clear();
    let mut light = CanvasSceneLight::new("optics-key", CanvasLightKind::Directional);
    light.direction = [-0.4, 0.0, -1.0];
    light.color = [1.0, 0.5, 0.25];
    light.intensity = 1.0;
    actual.lights = if ibl { vec![] } else { vec![light] };
    assets
        .textures
        .push(texture("optics-factor", false, [0, 0, 0, 64]));
    assets
        .textures
        .push(texture("optics-color", true, [0, 255, 255, 255]));
    let mut reference = actual.clone();
    for (index, case) in cases.iter().copied().enumerate() {
        let key = format!("optics-material-{index}");
        let textures = if case.raw == 2 {
            RenderMaterialTextures {
                specular: Some(xor_asset::MaterialSpecularTextures {
                    factor: Some("optics-factor".into()),
                    color: Some("optics-color".into()),
                    ..Default::default()
                }),
                ..Default::default()
            }
        } else {
            Default::default()
        };
        assets.materials.push(support::material(
            &key,
            cases::raw_surface(case.raw),
            textures,
            programs::compiled(case),
        ));
        let mut object = original.clone();
        object.id = format!("optics-object-{index}");
        object.position = [
            (index % 6) as f32 * 0.72 - 1.8,
            0.9 - (index / 6) as f32 * 0.6,
            0.0,
        ];
        object.scale = [0.25, 0.2, 1.0];
        object.material = Default::default();
        support::bind(&mut object, &key);
        let mut oracle = object.clone();
        oracle.material = Default::default();
        oracle.material.inline_surface = cases::expected(case);
        actual.objects.push(object);
        reference.objects.push(oracle);
    }
    if ibl {
        let source = xor_asset::importers::environment::EnvironmentPayload::from_rgba32f(
            8,
            4,
            vec![[1.0, 0.5, 0.25, 1.0]; 32].into(),
            Default::default(),
        )
        .unwrap();
        let environment = crate::production::RenderEnvironmentAsset::from_payload(
            "optics-ibl",
            "Optics真实IBL",
            1,
            source,
        )
        .unwrap();
        actual.environment.mode = EnvironmentMode::HdrIbl;
        actual.environment.asset_key = Some(environment.asset_key().clone());
        reference.environment = actual.environment.clone();
        assets.environments.push(environment);
    }
    Fixture {
        actual,
        reference,
        assets,
        cases,
    }
}
pub(super) fn texture(
    key: &str,
    srgb: bool,
    pixel: [u8; 4],
) -> crate::production::RenderTextureAsset {
    let mut value = support::texture(key, srgb, 1, pixel.to_vec());
    value.mip_provenance = Some(
        xor_asset::TextureMipProvenance::v1(if srgb {
            xor_asset::TextureMipRecipe::Color {
                alpha: xor_asset::TextureAlphaFilter::Independent,
            }
        } else {
            xor_asset::TextureMipRecipe::LinearData
        })
        .unwrap(),
    );
    value
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_optional_pipeline_limit: 256,
        scene_msaa: SceneMsaaMode::Disabled,
        specular_aa: SpecularAaMode::Disabled,
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        gpu_environment_ibl: scene.environment.mode == EnvironmentMode::HdrIbl,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> capture::Capture {
    for attempt in 0..8 {
        let image = super::super::super::fixture::draw(
            renderer,
            context,
            scene,
            &format!("{label}-step{attempt}"),
        );
        if scene.environment.mode != EnvironmentMode::HdrIbl
            || renderer.diagnostics().environment.ready
        {
            return image;
        }
    }
    panic!("真实IBL在8帧内未ready")
}
