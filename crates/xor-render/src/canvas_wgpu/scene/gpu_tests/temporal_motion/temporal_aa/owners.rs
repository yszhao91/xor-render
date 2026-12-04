//! 只观察原BG配对owner；NoRender先保持所有旧读者，再精确验证最后observer退款。
use super::*;

#[derive(Clone)]
pub(super) struct Inputs {
    pub color: TemporalColorBindingsSnapshot,
    pub motion: TemporalBindingsSnapshot,
}
pub(super) fn inputs(renderer: &WgpuCanvasRenderer) -> Inputs {
    let color = renderer
        .scene
        .temporal_aa
        .test_color_inputs()
        .expect("实际TAA BG已commit")
        .clone();
    let motion = super::super::owners::inputs(renderer);
    assert_eq!(
        color.candidate_color().0.format(),
        wgpu::TextureFormat::Rgba16Float
    );
    assert_eq!(
        color.late_uniform().size(),
        16 * u64::from(color.view_offset(1))
    );
    let reactive = color.reactive_input().0;
    assert_eq!(reactive.format(), wgpu::TextureFormat::R8Unorm);
    assert_eq!([reactive.width(), reactive.height()], EXTENT);
    assert_eq!(
        reactive.usage(),
        wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST
    );
    Inputs { color, motion }
}
pub(super) fn different(a: &Inputs, b: &Inputs) {
    super::super::owners::different(&a.motion, &b.motion);
    for (left, right) in [
        (a.color.color_input().0, b.color.color_input().0),
        (a.color.depth_input().0, b.color.depth_input().0),
        (a.color.id_input().0, b.color.id_input().0),
        (a.color.reactive_input().0, b.color.reactive_input().0),
        (a.color.candidate_color().0, b.color.candidate_color().0),
    ] {
        assert_ne!(
            left, right,
            "不同编码的input/candidate不能复用mutable allocation"
        );
    }
    assert_ne!(a.color.late_uniform(), b.color.late_uniform());
}
fn retired_bytes(input: &Inputs) -> [u64; 2] {
    let target = input.motion.view_uniform().size()
        + input.color.late_uniform().size()
        + texture_bytes(input.color.color_input().0)
        + texture_bytes(input.color.depth_input().0)
        + texture_bytes(input.color.id_input().0)
        + texture_bytes(input.color.reactive_input().0)
        + texture_bytes(input.color.candidate_color().0);
    [input.motion.previous_input().size(), target]
}
fn texture_bytes(texture: &wgpu::Texture) -> u64 {
    assert_eq!(texture.sample_count(), 1);
    assert_eq!(texture.mip_level_count(), 1);
    let bytes = match texture.format() {
        wgpu::TextureFormat::Rgba16Float => 8,
        wgpu::TextureFormat::R32Float | wgpu::TextureFormat::R32Uint => 4,
        wgpu::TextureFormat::R8Unorm => 1,
        _ => panic!("实际冻结TAA格式"),
    };
    let extent = texture.size();
    u64::from(extent.width)
        * u64::from(extent.height)
        * u64::from(extent.depth_or_array_layers)
        * bytes
}
pub(super) fn no_render_and_retire(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    ledgers: &super::super::owners::Ledgers,
    observed: &mut Vec<Inputs>,
    previous: &capture::Capture,
) {
    let current = inputs(renderer);
    let before = ledgers.used();
    let sequence = renderer.scene.temporal_submitted_sequence();
    let diagnostics = renderer.diagnostics().clone();
    let empty = capture::submit(
        capture::encode(renderer, context, &[]).unwrap(),
        context,
        "e69-history-no-render",
    );
    assert!(empty.motion.metadata.is_empty() && empty.motion.raw.iter().all(Vec::is_empty));
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    assert_eq!(renderer.diagnostics().frame_index, diagnostics.frame_index);
    assert_eq!(renderer.diagnostics().work, diagnostics.work);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    let after = inputs(renderer);
    assert_eq!(current.color.color_input().0, after.color.color_input().0);
    assert_eq!(current.color.depth_input().0, after.color.depth_input().0);
    assert_eq!(current.color.id_input().0, after.color.id_input().0);
    assert_eq!(
        current.color.reactive_input().0,
        after.color.reactive_input().0
    );
    assert_eq!(
        current.color.candidate_color().0,
        after.color.candidate_color().0
    );
    assert_eq!(current.color.late_uniform(), after.color.late_uniform());
    assert_eq!(
        current.motion.previous_input(),
        after.motion.previous_input()
    );
    assert_eq!(current.motion.view_uniform(), after.motion.view_uniform());
    assert_eq!(empty.resolved, previous.resolved);
    assert_eq!(empty.inputs, previous.inputs);
    assert_eq!(empty.reactive, previous.reactive);
    assert_eq!(empty.uniforms, previous.uniforms);
    assert_eq!(
        before,
        ledgers.used(),
        "所有旧observer显式持有期间空帧不删除其费用"
    );
    // 原pool已退休完成/取消的纯读者，逐真实descriptor扣除最后旧observer。
    let mut refund = [0_u64; 2];
    for (index, old) in observed.iter().enumerate() {
        for other in &observed[index + 1..] {
            different(old, other);
        }
        if old.color.candidate_color().0 != current.color.candidate_color().0 {
            different(old, &current);
            let bytes = retired_bytes(old);
            refund[0] += bytes[0];
            refund[1] += bytes[1];
        }
    }
    assert!(refund.into_iter().all(|bytes| bytes > 0));
    observed.retain(|old| old.color.candidate_color().0 == current.color.candidate_color().0);
    let mut expected = before.clone();
    expected[2] -= refund[0];
    expected[5] -= refund[1];
    assert_eq!(
        expected,
        ledgers.used(),
        "只退原scene/target旧配对分配，其他预算严格不变"
    );
    json(
        "e69-history-observer-refunds",
        serde_json::json!({"before":before,"after":ledgers.used(),
        "actual_descriptor_refund_scene":refund[0],"actual_descriptor_refund_target":refund[1]}),
    );
    drop((current, after));
    let resumed = capture::draw(
        renderer,
        context,
        requests,
        observed,
        "e69-history-no-render-resume",
    );
    resumed.valid(true);
    resumed.previous_is(previous);
}
