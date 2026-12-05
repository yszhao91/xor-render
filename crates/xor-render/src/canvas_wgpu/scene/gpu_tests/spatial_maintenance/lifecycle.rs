//! held A/B独立任务尾，NoRender不推进，取消走原恢复；仅真实owner退款。
use super::*;
pub(super) fn frames(
    a: &mut WgpuCanvasRenderer,
    b: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    views: &[RenderCanvasRequest],
) {
    let budget = a.scene.visibility_budget.clone();
    let old_tree = a.scene.test_spatial_tree_owner().unwrap();
    let old_frame = a.scene.test_spatial_frame_owner().unwrap();
    let fee = budget.used_bytes();
    let empty =
        super::super::scene_msaa::fixture::encode(a, context, f::EXTENT, &[], 1, true, false)
            .unwrap();
    empty.submit(context);
    let current = a.scene.test_spatial_frame_owner().unwrap();
    assert!(current.1.same_allocation(&old_frame.1));
    assert!(a
        .scene
        .test_spatial_tree_owner()
        .unwrap()
        .1
        .same_allocation(&old_tree.1));
    assert_eq!(
        budget.used_bytes(),
        fee,
        "observer期间无新树或目录且NoRender不推进"
    );
    let stats = a.diagnostics().spatial;
    assert_eq!(
        (
            stats.maintenance_work_items,
            stats.coarse_roots_tested,
            stats.coarse_roots_rejected,
            stats.coarse_frame_copy_bytes
        ),
        (0, 0, 0, 0)
    );
    drop(current);
    let pending_a = f::encode(a, context, views).unwrap();
    let first = a.scene.test_spatial_frame_owner().unwrap();
    let mut changed = views.to_vec();
    let camera = &mut changed[0].view_camera.as_mut().unwrap().camera;
    camera.position[0] = 20_000.;
    camera.target = Some([20_000., 0., 0.]);
    let pending_b = f::encode(a, context, &changed).unwrap();
    let second = a.scene.test_spatial_frame_owner().unwrap();
    assert!(!first.1.same_allocation(&second.1));
    assert!(first.2.same_allocation(&second.2));
    assert!(first.3[0] > 0);
    assert_eq!(second.3[0], 0);
    let bi = pending_b.submit(context);
    let reference_b = f::draw(b, context, &changed);
    f::equal("e89-submit-B-before-A", &bi, &reference_b);
    let ai = pending_a.submit(context);
    let reference_a = f::draw(b, context, views);
    f::equal("e89-submit-A-after-B", &ai, &reference_a);
    let first_words = observation::words(context, &first.0);
    let second_words = observation::words(context, &second.0);
    let row = (first.2.bytes() / 4) as usize;
    assert_eq!(first_words[row], first.3[0]);
    assert_eq!(second_words[row], second.3[0]);
    let canceled = f::encode(a, context, views).unwrap();
    let canceled_owner = a.scene.test_spatial_frame_owner().unwrap();
    drop(canceled);
    assert!(a.upload_pool.scene_recovery_pending());
    let ai = f::draw(a, context, views);
    let bi = f::draw(b, context, views);
    f::equal("e89-cancel-authoritative-recovery", &ai, &bi);
    let recovered = a.scene.test_spatial_tree_owner().unwrap();
    assert!(!recovered.1.same_allocation(&old_tree.1));
    let before = budget.used_bytes();
    let exact = old_tree.1.bytes()
        + old_frame.1.bytes()
        + first.1.bytes()
        + second.1.bytes()
        + canceled_owner.1.bytes();
    // 每个root目录独立分配；树source票据为同owner，按真实allocation只计一次。
    assert!(!old_frame.1.same_allocation(&first.1));
    assert!(!second.1.same_allocation(&canceled_owner.1));
    drop(old_tree);
    drop(old_frame);
    drop(first);
    drop(second);
    drop(canceled_owner);
    assert_eq!(
        budget.used_bytes(),
        before - exact,
        "实际退休GPU目录末observer精确退款"
    );
}
pub(super) fn last_owner(renderer: WgpuCanvasRenderer, context: &Arc<xor_gpu::GpuContext>) {
    let budget = renderer.scene.visibility_budget.clone();
    let tree = renderer.scene.test_spatial_tree_owner().unwrap();
    let frame = renderer.scene.test_spatial_frame_owner().unwrap();
    assert!(tree.1.same_allocation(&frame.2));
    drop(renderer);
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    assert_eq!(budget.used_bytes(), tree.1.bytes() + frame.1.bytes());
    let exact = frame.1.bytes();
    drop(frame);
    assert_eq!(budget.used_bytes(), tree.1.bytes());
    drop(tree);
    assert_eq!(budget.used_bytes(), 0, "原hard ledger全部最后owner退款");
    assert!(exact > 0);
}
