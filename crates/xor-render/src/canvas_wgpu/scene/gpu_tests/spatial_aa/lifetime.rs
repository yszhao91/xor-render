//! AA真实附件的整批预算与取消/resize旧命令寿命，沿用既有前置拒绝和退款合同。
use super::super::target_budget::support::{uniform_bytes, uniform_capacity};
use super::{fixture::*, *};
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实GPU：FXAA新增4WH整批前置拒绝/零副作用、resize旧CommandBuffer保费与Drop重试"]
fn fxaa_attachment_budget_rejection_and_old_commands_keep_actual_versions() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let request64 = request(
        "AA64",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    );
    let request80 = request(
        "AA80",
        PhysicalCanvasRect::new(0, 0, 80, 80),
        RenderCanvasProfile::Scene3D,
    );
    let old_bytes = 16 * 64 * 64 + 8;
    let new_bytes = 16 * 80 * 80 + 8;
    let fixed = seed + 4;
    let mut denied = renderer(&device, SpatialAaMode::Fxaa, seed + old_bytes - 1);
    let revision = denied.scene_revision();
    assert!(
        matches!(encode(&mut denied,&device,&queue,[64,64],std::slice::from_ref(&request64)),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { resource:"生产帧附件", requested_bytes, reserved_bytes, .. }) if requested_bytes == old_bytes && reserved_bytes == seed)
    );
    assert!(denied.scene.targets.is_none());
    assert_eq!(denied.scene.target_budget.used_bytes(), seed);
    assert_eq!(denied.scene_revision(), revision);
    assert!(denied.assets_dirty && denied.scene_dirty);

    let mut active = renderer(
        &device,
        SpatialAaMode::Fxaa,
        fixed + old_bytes + new_bytes - 8,
    );
    assert_eq!(uniform_bytes(&active), seed);
    capture(
        &mut active,
        &device,
        &queue,
        std::slice::from_ref(&request64),
    );
    drop(active.upload_pool.begin(&device).unwrap());
    let (_, pending) = encode(
        &mut active,
        &device,
        &queue,
        [64, 64],
        std::slice::from_ref(&request64),
    )
    .unwrap();
    let held = pending.finish();
    let old_texture = active
        .scene
        .targets
        .as_ref()
        .unwrap()
        .perceptual
        .as_ref()
        .unwrap()
        .texture()
        .clone();
    let old_leases = active
        .scene
        .targets
        .as_ref()
        .unwrap()
        .resource_leases()
        .to_vec();
    let old_ids: Vec<_> = old_leases.iter().map(|lease| lease.id()).collect();
    let old_hdr = active.scene.targets.as_ref().unwrap().test_hdr_owner();
    let shadow = active.scene.shadow_families.family_for_view(0);
    let shadow_owner = (shadow.view.texture().clone(), shadow.lease.clone());
    let (_, grown) = encode(
        &mut active,
        &device,
        &queue,
        [80, 80],
        std::slice::from_ref(&request80),
    )
    .unwrap();
    queue.submit([grown.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    drop(active.upload_pool.begin(&device).unwrap());
    assert_eq!(
        active.scene.target_budget.used_bytes(),
        fixed + old_bytes + new_bytes - 8,
        "旧宿主CommandBuffer仍实际保留AA附件"
    );
    let shadow = active.scene.shadow_families.family_for_view(0);
    assert_eq!(
        shadow.view.texture(),
        &shadow_owner.0,
        "主图resize不得重建阴影"
    );
    assert!(shadow.lease.same_allocation(&shadow_owner.1));
    assert_ne!(
        active
            .scene
            .targets
            .as_ref()
            .unwrap()
            .perceptual
            .as_ref()
            .unwrap()
            .texture(),
        &old_texture
    );
    let current_texture = active
        .scene
        .targets
        .as_ref()
        .unwrap()
        .perceptual
        .as_ref()
        .unwrap()
        .texture()
        .clone();
    assert!(matches!(
        encode(
            &mut active,
            &device,
            &queue,
            [64, 64],
            std::slice::from_ref(&request64)
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件",
            ..
        })
    ));
    assert_eq!(
        active
            .scene
            .targets
            .as_ref()
            .unwrap()
            .perceptual
            .as_ref()
            .unwrap()
            .texture(),
        &current_texture
    );
    // 身份观察句柄与同allocation票据一起释放，不能制造裸owner提前退费。
    drop((old_texture, old_leases, current_texture));
    drop(held);
    drop(active.upload_pool.begin(&device).unwrap());
    assert_eq!(
        active.scene.target_budget.used_bytes(),
        fixed + old_bytes + new_bytes - 8,
        "旧命令已释放但idle缓存仍收费；共享零bank只收费一次"
    );
    assert_eq!(active.scene.target_pool.idle_bytes(), old_bytes - 8);
    let image = capture(
        &mut active,
        &device,
        &queue,
        std::slice::from_ref(&request64),
    );
    let mut fresh = renderer(&device, SpatialAaMode::Fxaa, u64::MAX);
    assert_eq!(
        active
            .scene
            .targets
            .as_ref()
            .unwrap()
            .resource_leases()
            .iter()
            .map(|lease| lease.id())
            .collect::<Vec<_>>(),
        old_ids
    );
    assert_eq!(
        old_hdr.upgrade().unwrap().texture(),
        active.scene.targets.as_ref().unwrap().hdr.texture(),
        "真实回用原Texture及全部原租约身份"
    );
    assert_eq!(
        image,
        capture(
            &mut fresh,
            &device,
            &queue,
            std::slice::from_ref(&request64)
        )
    );
    save("aa-budget-resize-retry", &active, &image);
}
