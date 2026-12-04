//! 实际ready IBL与Attributes四倍采样，沿同Spec资源族。
use super::super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests::specular_lighting) fn ibl(
    context: &Arc<GpuContext>,
    payload: &xor_asset::TexturePayload,
) {
    let (mut scene, mut assets) = data::data(payload);
    scene.lights.clear();
    let source = xor_asset::importers::environment::EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[1., 0.5, 0.25, 1.]; 32].into(),
        Default::default(),
    )
    .unwrap();
    let environment = crate::production::RenderEnvironmentAsset::from_payload(
        "e77-real-hdr",
        "高光IBL",
        1,
        source,
    )
    .unwrap();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(environment.asset_key().clone());
    assets.environments.push(environment);
    let mut config = data::config(
        SpecularAaMode::GeometricAndTexture,
        false,
        SceneMsaaMode::Disabled,
    );
    config.gpu_environment_ibl = true;
    let mut renderer = data::renderer(context, &scene, &assets, config);
    let request = data::request();
    let mut capture = None;
    for attempt in 0..8 {
        capture = Some(capture::draw(
            &mut renderer,
            context,
            std::slice::from_ref(&request),
            &format!("e77-ready-ibl-{attempt}"),
        ));
        if renderer.diagnostics().environment.ready {
            break;
        }
    }
    assert!(renderer.diagnostics().environment.ready);
    let actual = capture.unwrap();
    scene.objects[0]
        .material
        .inline_surface
        .specular
        .as_mut()
        .unwrap()
        .factor = 0.;
    renderer.set_scene(&scene);
    let off = capture::draw(&mut renderer, context, &[request], "e77-ibl-factor0");
    assert_ne!(actual.hdr, off.hdr);
    assert_eq!(actual.normal, off.normal);
    assert!(renderer.diagnostics().environment.ready);
}
pub(in crate::canvas_wgpu::scene::gpu_tests::specular_lighting) fn attributes(
    context: &Arc<GpuContext>,
    payload: &xor_asset::TexturePayload,
) {
    let (scene, assets) = data::data(payload);
    let mut renderer = data::renderer(
        context,
        &scene,
        &assets,
        data::config(
            SpecularAaMode::TextureFootprint,
            false,
            SceneMsaaMode::Msaa4x,
        ),
    );
    let request = data::request();
    let actual = capture::draw(
        &mut renderer,
        context,
        std::slice::from_ref(&request),
        "e77-attrs4x-two-slot",
    );
    assert!(!renderer.scene.pipelines.storage_instances);
    let mut off = scene.clone();
    off.objects[0].material.inline_textures.specular = None;
    renderer.set_scene(&off);
    let scalar = capture::draw(&mut renderer, context, &[request], "e77-attrs4x-scalar");
    assert_ne!(actual.hdr, scalar.hdr);
    assert_eq!(actual.normal, scalar.normal);
}
