use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs;
use crate::production::{EnvironmentDiagnostics, RenderEnvironmentAsset};

pub(super) fn renderer(
    device: &wgpu::Device,
    asset: &RenderEnvironmentAsset,
    reuse: bool,
) -> WgpuCanvasRenderer {
    let (scene, assets) = fixtures::scene(asset);
    let mut renderer =
        super::super::support::renderer(device, &scene, &assets, super::super::support::config());
    renderer
        .scene
        .environment
        .test_force_cook_binding_reuse(reuse)
        .unwrap();
    renderer
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> (
    super::super::support::frame::Capture,
    EnvironmentTestOutputs,
    EnvironmentDiagnostics,
    CookBindingSnapshot,
) {
    let pending = super::super::support::frame::encode(renderer, device, queue, [64, 64]).unwrap();
    let outputs = renderer.scene.environment.test_outputs().unwrap();
    let snapshot = renderer
        .scene
        .environment
        .test_cook_binding_snapshot()
        .unwrap();
    let diagnostics = renderer.diagnostics().environment.clone();
    let image = pending.submit(device, queue);
    super::super::support::save_frame(label, &image);
    super::super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(
            &serde_json::json!({"bindings": &snapshot, "environment": &diagnostics}),
        )
        .unwrap(),
    );
    super::super::state::settle(renderer, device, queue);
    (image, outputs, diagnostics, snapshot)
}

pub(super) fn compare(
    reference: &mut WgpuCanvasRenderer,
    candidate: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    dfg: bool,
    label: &str,
) {
    let (a_image, a, a_diag, a_bind) =
        draw(reference, device, queue, &format!("{label}-reference"));
    let (b_image, b, b_diag, b_bind) =
        draw(candidate, device, queue, &format!("{label}-candidate"));
    // 所有GPU派生原件先保存，再判任何计数/相等；不覆盖首失败数据。
    let mut results = Vec::new();
    for (kind, a, b, mips, faces) in [
        ("diffuse", &a.diffuse, &b.diffuse, 1, 6),
        (
            "prefilter",
            &a.prefilter,
            &b.prefilter,
            a.prefilter_mip_count,
            6,
        ),
        ("dfg", &a.dfg, &b.dfg, 1, 1),
    ] {
        for mip in 0..mips {
            for face in 0..faces {
                let a = capture::read(
                    a,
                    mip,
                    face,
                    device,
                    queue,
                    &format!("{label}-{kind}-{mip}-{face}-reference"),
                );
                let b = capture::read(
                    b,
                    mip,
                    face,
                    device,
                    queue,
                    &format!("{label}-{kind}-{mip}-{face}-candidate"),
                );
                let equal = a.width == b.width
                    && a.height == b.height
                    && a.pixels.len() == b.pixels.len()
                    && a.pixels
                        .iter()
                        .zip(&b.pixels)
                        .all(|(a, b)| a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits()));
                results.push((kind, mip, face, equal));
            }
        }
    }
    super::super::super::image::save(
        &format!("{label}-all-derived"),
        "json",
        &serde_json::to_vec_pretty(&results).unwrap(),
    );
    assert!(
        results.iter().all(|row| row.3),
        "同输入全派生逐bit不等：{results:?}"
    );
    assert_eq!(a_image, b_image);
    assert!(!a_bind.reuse && b_bind.reuse);
    assert_eq!(a_bind.offsets, b_bind.offsets);
    assert_eq!(a_bind.parameter_bytes, b_bind.parameter_bytes);
    assert_eq!(a_bind.recipe_count, b_bind.recipe_count);
    assert_eq!(a_bind.created_groups, a_bind.recipe_count);
    let full_groups = if width == 1024 { 21 } else { 23 };
    assert_eq!(b_bind.created_groups, full_groups - u32::from(!dfg));
    assert_eq!(
        b_bind.aliases.iter().copied().max().unwrap() + 1,
        b_bind.created_groups
    );
    assert_eq!(a_diag.evaluation_count, b_diag.evaluation_count);
    assert_eq!(a_diag.recipe_count, b_diag.recipe_count);
    assert_eq!(a_diag.dfg_cook_required, dfg);
    assert_eq!(
        a_diag.cook_diffuse_lanes_per_output,
        b_diag.cook_diffuse_lanes_per_output
    );
    assert_eq!(
        a_diag.memory.current_capacity_bytes,
        b_diag.memory.current_capacity_bytes
    );
    assert!(reference
        .scene
        .environment
        .test_cook_binding_snapshot()
        .is_none());
    assert!(candidate
        .scene
        .environment
        .test_cook_binding_snapshot()
        .is_none());
}
