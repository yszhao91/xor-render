//! 实际paid owner与Queue数据，NoRender/迟交/取消/严格额度不借松散差额。
use super::*;
pub(super) fn frames(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
) {
    let owner = actual.scene.test_hlod_owner(false).unwrap();
    let budget = actual.scene.visibility_budget.clone();
    let fee = budget.used_bytes();
    let empty =
        super::super::scene_msaa::fixture::encode(actual, context, f::EXTENT, &[], 1, true, false)
            .unwrap();
    empty.submit(context);
    assert!(actual
        .scene
        .test_hlod_owner(false)
        .unwrap()
        .lease
        .same_allocation(&owner.lease));
    assert_eq!(budget.used_bytes(), fee);
    assert_eq!(actual.diagnostics().hlod.frame_catalog_copy_bytes, 0);
    let pending_a = f::encode(actual, context, views).unwrap();
    let a = actual.scene.test_hlod_owner(false).unwrap();
    let mut reverse = views.to_vec();
    reverse[0].view_camera.as_mut().unwrap().camera.position[2] = 1.;
    reverse[1].view_camera.as_mut().unwrap().camera.position[2] = 5.;
    let pending_b = f::encode(actual, context, &reverse).unwrap();
    let b = actual.scene.test_hlod_owner(false).unwrap();
    assert!(!a.lease.same_allocation(&b.lease));
    let bi = pending_b.submit(context);
    // 独立mask参考把proxy放第二view；借swap视图后再交换参考mask，不模拟cut。
    let mut reference_scene = scene.clone();
    reference_scene.hlod_groups.clear();
    for object in &mut reference_scene.objects {
        object.layers = CanvasLayerMask::from_bits(if object.id == "proxy" {
            2
        } else if object.id.starts_with("fine-") {
            1
        } else {
            3
        });
    }
    let mut reference_views = reverse.clone();
    reference_views[0]
        .view_camera
        .as_mut()
        .unwrap()
        .camera
        .cull_mask = CanvasLayerMask::from_bits(1);
    reference_views[1]
        .view_camera
        .as_mut()
        .unwrap()
        .camera
        .cull_mask = CanvasLayerMask::from_bits(2);
    let mut reference = f::renderer(
        context,
        &reference_scene,
        assets,
        ProductionRendererConfig {
            hlod_mode: HlodMode::Disabled,
            ..config
        },
        false,
    );
    let expected = f::draw(&mut reference, context, &reference_views);
    f::equal("e92-submit-B-before-A", &bi, &expected);
    let ai = pending_a.submit(context);
    let expected = fixture::reference(context, scene, assets, config, views, true);
    f::equal("e92-submit-A-after-B", &ai, &expected);
    let first = observation::read(context, &a.buffer, "e92-held-A-cut");
    let second = observation::read(context, &b.buffer, "e92-held-B-cut");
    let index = a.test_source_bytes() as usize / 4;
    assert_eq!(first[index + 1], 1);
    assert_eq!(second[index + 1], 2);
    let cancelled = f::encode(actual, context, views).unwrap();
    let held = actual.scene.test_hlod_owner(false).unwrap();
    drop(cancelled);
    assert!(actual.upload_pool.scene_recovery_pending());
    let recovered = f::draw(actual, context, views);
    let expected = fixture::reference(context, scene, assets, config, views, true);
    f::equal("e92-cancel-recovery-cut", &recovered, &expected);
    let current = actual.scene.test_hlod_owner(false).unwrap();
    assert!(!held.lease.same_allocation(&current.lease));
    let before = budget.used_bytes();
    let exact = b.lease.bytes() + b.test_host_bytes();
    assert!(
        !a.lease.same_allocation(&held.lease),
        "Scene仍持B时新A必须是独立候选，不能复用observer里的A"
    );
    drop(b);
    assert_eq!(
        budget.used_bytes(),
        before - exact,
        "退休B目录的GPU+CPUcut末observer精确退款"
    );
    drop(owner);
    drop(a);
    drop(held);
    drop(current);
}
pub(super) fn budget(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
) {
    let mut exact = f::renderer(context, scene, assets, config, false);
    f::draw(&mut exact, context, views);
    let used = exact.scene.visibility_budget.used_bytes();
    assert!(used > 0);
    let limited = ProductionRendererConfig {
        visibility_budget_bytes: used - 1,
        ..config
    };
    let mut renderer = f::renderer(context, scene, assets, limited, false);
    let budget = renderer.scene.visibility_budget.clone();
    let before = budget.used_bytes();
    assert!(matches!(
        f::encode(&mut renderer, context, views),
        Err(crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(
        budget.used_bytes(),
        before,
        "一字节不足不能留下半代HLOD owner"
    );
    assert!(renderer.scene.test_hlod_owner(false).is_none());
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
}
pub(super) fn last_owner(renderer: WgpuCanvasRenderer, context: &Arc<xor_gpu::GpuContext>) {
    let budget = renderer.scene.visibility_budget.clone();
    let owner = renderer.scene.test_hlod_owner(false).unwrap();
    let exact = owner.lease.bytes() + owner.test_source_bytes() + owner.test_host_bytes();
    drop(renderer);
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    assert_eq!(
        budget.used_bytes(),
        exact,
        "剩下实际held目录/其source与CPUcut收费"
    );
    drop(owner);
    assert_eq!(budget.used_bytes(), 0, "最后目录observer退还原额度");
}
