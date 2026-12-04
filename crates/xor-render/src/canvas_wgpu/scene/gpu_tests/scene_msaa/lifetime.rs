//! 实际MSAA附件的预算前置拒绝及未提交旧命令全活收费。
use super::super::target_budget::support::{uniform_bytes, uniform_capacity};
use super::{fixture::*, *};
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实GPU：4×全部附件整体拒绝/零副作用，resize旧CommandBuffer保费及取消后重试"]
fn msaa4x_attachment_budget_rejection_retains_old_command_versions_and_retry_image() {
    let context = context();
    let seed = uniform_capacity(context.device());
    let request64 = request(
        "MSAA64",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Scene3D,
    );
    let request80 = request(
        "MSAA80",
        PhysicalCanvasRect::new(0, 0, 80, 80),
        RenderCanvasProfile::Scene3D,
    );
    let old_bytes = 56 * 64 * 64 + 8;
    let new_bytes = 56 * 80 * 80 + 8;
    let fixed = seed + 4;
    let mut denied = renderer(
        &context,
        config(SceneMsaaMode::Msaa4x, seed + old_bytes - 1),
        1,
    );
    let revision = denied.scene_revision();
    assert!(
        matches!(encode(&mut denied, &context, [64,64], std::slice::from_ref(&request64), 1, true, false), Err(CanvasRenderError::GpuResourceBudgetExceeded { resource:"生产帧附件", requested_bytes, reserved_bytes, .. }) if requested_bytes == old_bytes && reserved_bytes == seed)
    );
    assert!(denied.scene.targets.is_none());
    assert_eq!(denied.scene.target_budget.used_bytes(), seed);
    assert_eq!(denied.scene_revision(), revision);
    assert!(denied.assets_dirty && denied.scene_dirty);

    let mut active = renderer(
        &context,
        config(SceneMsaaMode::Msaa4x, fixed + old_bytes + new_bytes - 8),
        1,
    );
    assert_eq!(uniform_bytes(&active), seed);
    capture(&mut active, &context, std::slice::from_ref(&request64));
    drop(active.upload_pool.begin(context.device()).unwrap());
    let pending = encode(
        &mut active,
        &context,
        [64, 64],
        std::slice::from_ref(&request64),
        1,
        true,
        false,
    )
    .unwrap();
    let held = pending.encoder.finish();
    let old_texture = active
        .scene
        .targets
        .as_ref()
        .unwrap()
        .hdr_attachment()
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
    let grown = encode(
        &mut active,
        &context,
        [80, 80],
        std::slice::from_ref(&request80),
        1,
        true,
        false,
    )
    .unwrap();
    context.queue().submit([grown.encoder.finish()]);
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    drop(active.upload_pool.begin(context.device()).unwrap());
    assert_eq!(
        active.scene.target_budget.used_bytes(),
        fixed + old_bytes + new_bytes - 8,
        "实际旧CommandBuffer必须保留多采样颜色和深度收费"
    );
    let shadow = active.scene.shadow_families.family_for_view(0);
    assert_eq!(
        shadow.view.texture(),
        &shadow_owner.0,
        "主图resize不得重建阴影"
    );
    assert!(shadow.lease.same_allocation(&shadow_owner.1));
    let current_texture = active
        .scene
        .targets
        .as_ref()
        .unwrap()
        .hdr_attachment()
        .texture()
        .clone();
    assert_ne!(current_texture, old_texture);
    assert!(matches!(
        encode(
            &mut active,
            &context,
            [64, 64],
            std::slice::from_ref(&request64),
            1,
            true,
            false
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
            .hdr_attachment()
            .texture(),
        &current_texture
    );
    drop((current_texture, old_texture, old_leases));
    drop(held);
    drop(active.upload_pool.begin(context.device()).unwrap());
    assert_eq!(
        active.scene.target_budget.used_bytes(),
        fixed + old_bytes + new_bytes - 8,
        "原host退役后闲置池继续全额收费，8B零bank只有一份"
    );
    assert_eq!(active.scene.target_pool.idle_bytes(), old_bytes - 8);
    let retried = capture(&mut active, &context, std::slice::from_ref(&request64));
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
        "重试必须回用原Texture，而非仅得到相同费用"
    );
    let mut fresh = renderer(&context, config(SceneMsaaMode::Msaa4x, u64::MAX), 1);
    let reference = capture(&mut fresh, &context, std::slice::from_ref(&request64));
    assert_eq!(retried.output, reference.output);
    assert_eq!(retried.hdr, reference.hdr);
    save("msaa4x-budget-resize-retry", &active, &context, &retried);
}
