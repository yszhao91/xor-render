//! 沿原Renderer/真实附件与原submit，不安装伪lightmap或独立PBR Shader。
use super::super::target_budget::support::{self, Capture};
use super::pending::Pending;
use super::*;
use crate::production::{RenderAssetSnapshot, SceneMsaaMode};
pub(super) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::super::materials::lightmap::test_fixture::fixture();
    scene.environment.mode = crate::canvas_scene::EnvironmentMode::Disabled;
    // fixture安装之后改环境会失效receipt，所以按真正当前输入重建同manifest。
    let mut assets = assets;
    super::super::super::materials::lightmap::test_fixture::install(
        &mut scene,
        &mut assets,
        1,
        [[8., 4., 2., 1.], [2., 8., 4., 1.]],
    );
    (scene, assets)
}
pub(super) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    msaa: bool,
) -> WgpuCanvasRenderer {
    configure(
        WgpuCanvasRenderer::with_config(device, FORMAT, 1, config(msaa)),
        scene,
        assets,
    )
}
pub(super) fn renderer_context(
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    msaa: bool,
) -> WgpuCanvasRenderer {
    configure(
        WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config(msaa)).unwrap(),
        scene,
        assets,
    )
}
fn config(msaa: bool) -> ProductionRendererConfig {
    let mut config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        scene_msaa: if msaa {
            SceneMsaaMode::Msaa4x
        } else {
            SceneMsaaMode::Disabled
        },
        ..Default::default()
    };
    config.bloom.enabled = false;
    config
}
fn configure(
    mut r: WgpuCanvasRenderer,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_assets(assets);
    r.set_scene(scene);
    r
}
pub(super) fn pending(r: &mut WgpuCanvasRenderer, d: &wgpu::Device, q: &wgpu::Queue) -> Pending {
    let mut request = support::request([64; 2]);
    request.profile = crate::canvas::RenderCanvasProfile::Game;
    super::pending::encode(r, d, q, &[request])
}
pub(super) fn draw(r: &mut WgpuCanvasRenderer, d: &wgpu::Device, q: &wgpu::Queue) -> Capture {
    pending(r, d, q).submit(d, q)
}
pub(super) fn fresh(
    d: &wgpu::Device,
    q: &wgpu::Queue,
    s: &CanvasSceneSnapshot,
    a: &RenderAssetSnapshot,
    msaa: bool,
) -> Capture {
    draw(&mut renderer(d, s, a, msaa), d, q)
}
/// MSAA参考沿被测Renderer的同一真实Context factory准入，不伪造裸设备能力。
pub(super) fn reference_renderer(
    actual: &WgpuCanvasRenderer,
    d: &wgpu::Device,
    s: &CanvasSceneSnapshot,
    a: &RenderAssetSnapshot,
    msaa: bool,
) -> WgpuCanvasRenderer {
    actual.gpu_context.as_ref().map_or_else(
        || renderer(d, s, a, msaa),
        |context| renderer_context(context, s, a, msaa),
    )
}
pub(super) fn reference(
    actual: &WgpuCanvasRenderer,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    s: &CanvasSceneSnapshot,
    a: &RenderAssetSnapshot,
    msaa: bool,
) -> Capture {
    draw(&mut reference_renderer(actual, d, s, a, msaa), d, q)
}
/// Storage提交后冷mesh参数已释放；观测同实际持久行，Attributes保原Uniform来源。
pub(super) fn parameters(
    r: &WgpuCanvasRenderer,
    draw: usize,
) -> crate::canvas_wgpu::scene::materials::MaterialParameters {
    r.scene
        .instance_buffers
        .material_parameters_for_draw(draw as u32)
        .unwrap_or_else(|| {
            let mesh = &r.scene.mesh;
            mesh.material_parameters[mesh.instance_materials[draw] as usize]
        })
}
pub(super) fn save(label: &str, c: &Capture) {
    image::save(label, "rgba", &c.output);
    image::save(label, "rgba16f", &c.hdr);
    assert_eq!(c.output.len(), 64 * 64 * 4);
    assert_eq!(c.hdr.len(), 64 * 64 * 8);
    for v in c.hdr.as_chunks::<2>().0 {
        assert!(hdr_probe::half(u16::from_le_bytes(*v)).is_finite());
    }
}
pub(super) fn equal(label: &str, a: &Capture, b: &Capture) {
    save(label, a);
    save(&format!("{label}-reference"), b);
    assert_eq!(a.output, b.output, "{label}实际RGBA");
    assert_eq!(a.hdr, b.hdr, "{label}实际HDR");
}
pub(super) fn install(
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
    revision: u64,
    colors: [[f32; 4]; 2],
) {
    super::super::super::materials::lightmap::test_fixture::install(
        scene, assets, revision, colors,
    );
}
