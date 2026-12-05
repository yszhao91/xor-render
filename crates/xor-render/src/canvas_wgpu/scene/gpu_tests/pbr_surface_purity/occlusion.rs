//! 真HDR间接光整体受AO控制；直接光、发光和unlit保留独立作者语义。
use super::*;
use crate::{
    canvas_scene::{CanvasLightKind, CanvasSceneEnvironment, CanvasSceneLight},
    production::{EnvironmentUpdatePolicy, RenderEnvironmentAsset},
};
use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};

fn environment() -> RenderEnvironmentAsset {
    let payload = EnvironmentPayload::from_rgba32f(
        16,
        8,
        vec![[0.7, 0.5, 0.3, 1.0]; 16 * 8].into(),
        EnvironmentMetadata::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("pbr-purity", "constant-hdr", 1, payload).unwrap()
}

fn ao(assets: &mut RenderAssetSnapshot, value: u8, revision: u64) {
    let texture = assets
        .textures
        .iter_mut()
        .find(|texture| texture.key == "purity-ao")
        .unwrap();
    texture.revision = revision;
    for mip in &mut texture.mips {
        mip.rgba8 = [value, 0, 0, 255]
            .repeat(usize::try_from(mip.width * mip.height).unwrap())
            .into();
    }
}

fn frame(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> scene_msaa::fixture::Capture {
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "surface-purity-ao".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        view_camera: Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera: scene.camera.unwrap(),
            cut_revision: 0,
        }),
        clear_color: [0.0, 0.0, 0.0, 1.0],
    };
    let capture = scene_msaa::fixture::encode(renderer, context, EXTENT, &[request], 1, true, true)
        .unwrap()
        .submit(context);
    data_layers::fixture::save(label, renderer, &capture);
    capture
}

fn ready(renderer: &WgpuCanvasRenderer) -> bool {
    let environment = &renderer.diagnostics().environment;
    environment.recorded
        && environment.ready
        && environment.supported_cook
        && environment.supported_sampling
        && environment.actual_mode == EnvironmentMode::HdrIbl
        && environment.source_size.iter().all(|size| *size > 0)
}

fn positive(capture: &scene_msaa::fixture::Capture) {
    assert!(capture
        .hdr
        .as_chunks::<8>()
        .0
        .iter()
        .any(|pixel| pixel[..6].iter().any(|byte| *byte != 0)));
}

fn step(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    label: &str,
) -> scene_msaa::fixture::Capture {
    // 每个作者材质数值版本显式递增，合同不依赖同revision的改值容错。
    let mut versioned = assets.clone();
    versioned.materials[0].revision = renderer.diagnostics().frame_index + 1;
    renderer.set_assets(&versioned);
    renderer.set_scene(scene);
    let capture = frame(renderer, context, scene, label);
    assert!(ready(renderer), "只有真HDR ready帧能证明AO消费");
    // 全帧work=Plane两三角形+天空一三角形+Tonemap一三角形，不含观察probe。
    assert_eq!(renderer.diagnostics().work.indexed_draw_calls, 1);
    assert_eq!(renderer.diagnostics().work.submitted_triangles, 4);
    capture
}

pub(super) fn contract() {
    // AO算法与实例入口无关；平移子合同已覆盖两路，本子合同仅一个真实Storage设备。
    let context = context(false);
    let mut assets = assets(true, false);
    let hdr = environment();
    let mut scene = scene(0.0);
    scene.environment = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(hdr.asset_key().clone()),
        ..Default::default()
    };
    assets.environments.push(hdr);
    let surface = &mut assets.materials[0].surface;
    surface.unlit = false;
    surface.metallic = 1.0;
    surface.emissive_strength = 0.0;
    // MR蓝=255，避免名义metallic1被贴图乘成非金属而遮住原纯金属缺陷。
    let mr = assets
        .textures
        .iter_mut()
        .find(|texture| texture.key == "purity-mr")
        .unwrap();
    for mip in &mut mr.mips {
        mip.rgba8 = [0, 170, 255, 255]
            .repeat(usize::try_from(mip.width * mip.height).unwrap())
            .into();
    }
    ao(&mut assets, 255, 1);
    let mut config = configuration();
    config.gpu_environment_ibl = true;
    config.environment_update_policy = EnvironmentUpdatePolicy::Immediate;
    let mut renderer = WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    for index in 0..8 {
        frame(
            &mut renderer,
            &context,
            &scene,
            &format!("pbr-ao-warm-{index}"),
        );
        if ready(&renderer) {
            break;
        }
    }
    assert!(ready(&renderer), "8个真实提交后HDR必须就绪");
    let one = step(&mut renderer, &context, &scene, &assets, "pbr-ao-one");
    positive(&one);
    ao(&mut assets, 0, 2);
    let zero = step(&mut renderer, &context, &scene, &assets, "pbr-ao-zero");
    assert!(zero
        .hdr
        .as_chunks::<8>()
        .0
        .iter()
        .all(|pixel| pixel[..6] == [0; 6]));
    assert_ne!(one.hdr, zero.hdr, "纯金属真实IBL必须被AO抑制");

    assets.materials[0].surface.occlusion_strength = 0.0;
    let strength_zero = step(
        &mut renderer,
        &context,
        &scene,
        &assets,
        "pbr-ao-strength-zero",
    );
    positive(&strength_zero);
    let mut absent = assets.clone();
    absent.materials[0].textures.occlusion = None;
    absent.materials[0].surface.occlusion_strength = 1.0;
    let absent = step(&mut renderer, &context, &scene, &absent, "pbr-ao-absent");
    data_layers::fixture::equal("pbr-ao-strength-vs-absent", &strength_zero, &absent);

    assets.materials[0].surface.occlusion_strength = 1.0;
    let mut direct = scene.clone();
    let mut light = CanvasSceneLight::new("ao-direct", CanvasLightKind::Directional);
    light.direction = [0.0, -1.0, 0.0];
    light.intensity = 1000.0;
    direct.lights.push(light);
    let direct = step(
        &mut renderer,
        &context,
        &direct,
        &assets,
        "pbr-ao-zero-direct",
    );
    positive(&direct);
    assets.materials[0].surface.emissive_strength = 1.0;
    let emission = step(
        &mut renderer,
        &context,
        &scene,
        &assets,
        "pbr-ao-zero-emissive",
    );
    positive(&emission);
    assets.materials[0].surface.emissive_strength = 0.0;
    assets.materials[0].surface.unlit = true;
    let unlit = step(
        &mut renderer,
        &context,
        &scene,
        &assets,
        "pbr-ao-zero-unlit",
    );
    positive(&unlit);
}
