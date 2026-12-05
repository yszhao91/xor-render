//! 真实Device和公开帧路径的预算/输入表上限提前拒绝；失败原件保存后核CPU/GPU authority。
use super::*;

fn reject_unchanged(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> CanvasRenderError {
    // 已提交帧的日志在生产begin阶段正常退役；拒绝合同从退役后的基线核对。
    // 保留严格相等断言：失败帧不能追加任何新传输，也不能更改CPU/GPU权威状态。
    drop(renderer.upload_pool.begin(device).unwrap());
    let before = super::super::asset_admission::snapshot(renderer);
    let gpu = super::super::asset_admission::object_buffers(renderer);
    let bindings = renderer
        .scene
        .materials
        .as_ref()
        .map(|_| super::super::asset_admission::material_bindings(renderer));
    let accepted = renderer.scene.accepted_lod_chains.clone();
    let diagnostic = serde_json::to_value(renderer.diagnostics()).unwrap();
    let lod = renderer
        .scene
        .lod
        .as_ref()
        .map(|l| l.test_outputs().map(Clone::clone));
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
        renderer.pending_instances.clone(),
    );
    let pending = renderer.upload_pool.test_pending_transfer_count();
    let result = capture::encode(renderer, device, queue, &[fixture::views()[0].clone()]);
    let error = match result {
        Err(error) => error,
        Ok(_) => panic!("{label} 必须在任何业务提交前拒绝"),
    };
    let json = serde_json::json!({"error":format!("{error:?}"),"pending_before":pending,
        "pending_after":renderer.upload_pool.test_pending_transfer_count(),
        "gpu_buffers_equal":super::super::asset_admission::object_buffers(renderer)==gpu,
        "lod_handles_equal":renderer.scene.lod.as_ref().map(|l|l.test_outputs().map(Clone::clone))==lod});
    super::super::image::save(
        label,
        "json",
        serde_json::to_string_pretty(&json).unwrap().as_bytes(),
    );
    assert_eq!(super::super::asset_admission::snapshot(renderer), before);
    assert_eq!(super::super::asset_admission::object_buffers(renderer), gpu);
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .map(|_| super::super::asset_admission::material_bindings(renderer)),
        bindings
    );
    assert_eq!(renderer.scene.accepted_lod_chains, accepted);
    assert_eq!(
        serde_json::to_value(renderer.diagnostics()).unwrap(),
        diagnostic
    );
    assert_eq!(
        renderer
            .scene
            .lod
            .as_ref()
            .map(|l| l.test_outputs().map(Clone::clone)),
        lod
    );
    assert_eq!(
        (
            renderer.assets_dirty,
            renderer.scene_dirty,
            renderer.lighting_dirty,
            renderer.pending_instances.clone()
        ),
        dirty
    );
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), pending);
    error
}

#[test]
#[ignore = "真实GPU：LOD预算少1/实际wholeStorage上限/M1互斥纯拒绝，能力不足base图像"]
fn public_lod_joint_admission_rejects_before_asset_scene_commit() {
    let (device, queue) = device(false);
    let scene = fixture::scene();
    let assets = fixture::assets();
    let view = fixture::views()[0].clone();
    let mut probe = fixture::renderer(&device, &scene, &assets, fixture::config());
    capture::draw(&mut probe, &device, &queue, std::slice::from_ref(&view));
    let bytes = probe.scene.lod.as_ref().unwrap().capacity_bytes;
    let mut config = fixture::config();
    config.mesh_lod_budget_bytes = bytes - 1;
    let mut denied = fixture::renderer(&device, &scene, &assets, config);
    let error = reject_unchanged(&mut denied, &device, &queue, "lod-budget-minus-one");
    assert!(
        matches!(error,CanvasRenderError::SceneBufferCapacityExceeded {
        resource:"GPU LOD单计划逻辑容量",required_bytes,max_bytes } if required_bytes==bytes && max_bytes==bytes-1)
    );
    let mut conflict = fixture::config();
    conflict.gpu_occlusion_producer = true;
    let mut denied = fixture::renderer(&device, &scene, &assets, conflict);
    let error = reject_unchanged(&mut denied, &device, &queue, "lod-m1-conflict");
    assert!(
        matches!(error,CanvasRenderError::InvalidSceneInstance { ref object_id,
        reason:"LOD像素误差必须有限且为正；当前LOD与M1遮挡producer配置互斥" } if object_id=="__xor_lod_frame")
    );

    // 实际requested whole-binding限2048B仍支持112B seed，20对象需2240B，规模仅20。
    let (small, small_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffer_binding_size: 2048,
            ..Default::default()
        }),
    );
    let mut prior = scene.clone();
    prior.objects.truncate(1);
    let mut limited = fixture::renderer(&small, &prior, &assets, fixture::config());
    capture::draw(
        &mut limited,
        &small,
        &small_queue,
        std::slice::from_ref(&view),
    );
    let mut expanded = prior.clone();
    for index in 1..20 {
        let mut object = prior.objects[0].clone();
        object.id = format!("slot-{index}");
        expanded.objects.push(object);
    }
    let mut newer = assets.clone();
    newer.mesh_lods[0].revision = 2;
    limited.set_assets(&newer);
    limited.set_scene(&expanded);
    let error = reject_unchanged(&mut limited, &small, &small_queue, "lod-whole-storage");
    assert!(
        matches!(error,CanvasRenderError::SceneBufferCapacityExceeded { required_bytes,max_bytes:2048,.. } if required_bytes>2048)
    );

    let (fallback, fallback_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 7,
            ..Default::default()
        }),
    );
    let mut unsupported = fixture::renderer(&fallback, &scene, &assets, fixture::config());
    let actual = capture::draw(
        &mut unsupported,
        &fallback,
        &fallback_queue,
        std::slice::from_ref(&view),
    );
    assert!(unsupported
        .scene
        .lod_active_views
        .iter()
        .all(|active| !*active));
    let mut config = fixture::config();
    config.gpu_mesh_lod = false;
    let mut reference = fixture::renderer(&fallback, &scene, &assets, config);
    let expected = capture::draw(&mut reference, &fallback, &fallback_queue, &[view]);
    capture::full_equal("lod-low-storage-base", &actual, &expected);
}
