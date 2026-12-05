//! 正式Renderer与实际提交；等待仅验收使用，不在产品热路径加入等待。
pub(super) use super::super::support::frame;
use super::*;

pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        environment_update_policy: EnvironmentUpdatePolicy::Bounded,
        ..super::super::support::config()
    }
}

pub(super) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    super::super::support::renderer(device, scene, assets, config)
}

pub(super) fn set_source(renderer: &mut WgpuCanvasRenderer, source: &RenderEnvironmentAsset) {
    let (scene, assets) = fixtures::scene(source);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
}

pub(super) fn update(
    diagnostics: &EnvironmentDiagnostics,
) -> &crate::production::EnvironmentUpdateDiagnostics {
    diagnostics
        .update
        .as_ref()
        .expect("Bounded生产帧必须报告实际进度")
}

pub(super) fn quota(diagnostics: &EnvironmentDiagnostics) {
    let progress = update(diagnostics);
    assert!(diagnostics.evaluation_count <= 4_194_304);
    assert!(progress
        .source_new_bytes
        .checked_add(progress.source_replayed_bytes)
        .is_some_and(|bytes| bytes <= 8_388_608));
    assert!(
        progress.source_new_bytes == 0 || progress.source_replayed_bytes == 0,
        "旧source journal存在时必须阻止新增source行"
    );
    assert_eq!(diagnostics.zero_weight_fallbacks, None);
    assert!(!diagnostics.zero_weight_gpu_measured);
}

pub(super) fn step(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> (frame::Capture, EnvironmentDiagnostics) {
    let pending = frame::encode(renderer, device, queue, [64, 64]).unwrap();
    let diagnostics = renderer.diagnostics().environment.clone();
    quota(&diagnostics);
    let capture = pending.submit(device, queue);
    super::super::support::save_frame(label, &capture);
    super::super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(&diagnostics).unwrap(),
    );
    (capture, diagnostics)
}

pub(super) fn ready(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &RenderEnvironmentAsset,
    label: &str,
) -> frame::Capture {
    for index in 0..512 {
        let (capture, diagnostics) = step(renderer, device, queue, &format!("{label}-{index}"));
        if diagnostics.ready
            && update(&diagnostics)
                .active
                .as_ref()
                .is_some_and(|identity| {
                    identity.revision == source.revision()
                        && identity.content_id == source.content_id()
                })
        {
            assert!(update(&diagnostics).candidate.is_none());
            return capture;
        }
    }
    panic!("真实分帧环境512个实际提交后未完成，不能以超时冒充Ready");
}

pub(super) fn immediate(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> frame::Capture {
    super::super::state::fresh(
        device,
        queue,
        scene,
        assets,
        super::super::support::config(),
    )
}

pub(super) fn immediate_outputs(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> (
    frame::Capture,
    crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs,
) {
    let mut renderer =
        super::super::support::renderer(device, scene, assets, super::super::support::config());
    let image = frame::encode(&mut renderer, device, queue, [64, 64])
        .unwrap()
        .submit(device, queue);
    super::super::state::settle(&mut renderer, device, queue);
    let outputs = renderer.scene.environment.test_outputs().unwrap();
    assert!(outputs.panorama.is_none() && outputs.source_cube.is_none());
    (image, outputs)
}

/// 相同Device/模式的派生GPU全纹理逐bit比较；f64解释是finite half位码的单射。
pub(super) fn compare_derived(
    actual: &crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs,
    expected: &crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) {
    for (kind, a, b, mips, faces) in [
        ("diffuse", &actual.diffuse, &expected.diffuse, 1, 6),
        (
            "prefilter",
            &actual.prefilter,
            &expected.prefilter,
            actual.prefilter_mip_count,
            6,
        ),
        ("dfg", &actual.dfg, &expected.dfg, 1, 1),
    ] {
        assert_eq!(a.texture.format(), b.texture.format());
        assert_eq!(a.texture.mip_level_count(), b.texture.mip_level_count());
        for mip in 0..mips {
            for face in 0..faces {
                let a = capture::read(
                    a,
                    mip,
                    face,
                    device,
                    queue,
                    &format!("{label}-{kind}-mip{mip}-face{face}-actual"),
                );
                let b = capture::read(
                    b,
                    mip,
                    face,
                    device,
                    queue,
                    &format!("{label}-{kind}-mip{mip}-face{face}-immediate"),
                );
                assert_eq!((a.width, a.height), (b.width, b.height));
                assert_eq!(a.pixels.len(), b.pixels.len());
                let first =
                    a.pixels.iter().zip(&b.pixels).position(|(a, b)| {
                        a.iter().zip(b).any(|(a, b)| a.to_bits() != b.to_bits())
                    });
                assert_eq!(
                    first, None,
                    "{kind} mip{mip} face{face}实际纹理首不同像素={first:?}"
                );
            }
        }
    }
}

pub(super) fn no_render(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> frame::Pending {
    super::super::state::no_render(renderer, device, queue)
}
