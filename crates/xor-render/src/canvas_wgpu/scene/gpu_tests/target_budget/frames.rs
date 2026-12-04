//! 三版真实附件resize：完成前缀不代表更早宿主命令已释放。
use super::super::asset_admission::{material_bindings, object_buffers, snapshot};
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：64→80→96旧宿主读者收费，目标拒绝全状态保持，最后Drop后重试fresh"]
fn resized_targets_keep_host_owned_versions_charged_after_completed_prefix_cleanup() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let fixed = seed + 4;
    let bank = 8;
    let main64 = 12 * 64 * 64;
    let main80 = 12 * 80 * 80;
    let main96 = 12 * 96 * 96;
    let limit = fixed + bank + main80 + main96;
    let scene = super::super::texture_uploads::scene();
    let old_assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    let mut renderer = renderer(&device, &scene, &old_assets, limit);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let held_command = held.encoder.finish();
    // 80帧重放先前上传并完成；64命令只取消而不在80之后晚提交。
    let second = encode(&mut renderer, &device, &queue, [80, 80])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "target-resize-80",
        &second,
        &fresh(&device, &queue, &scene, &old_assets, [80, 80]),
    );
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        fixed + bank + main64 + main80,
        "完成前缀清理不能退仍由host CommandBuffer拥有的64附件"
    );

    let mut new_assets = super::super::texture_uploads::assets([30, 20, 180, 255], 2, [37, 19]);
    new_assets.meshes[0].revision = 2;
    let mut expanded = scene.clone();
    expanded.objects[0].position = [0.15, 0.0, 0.0];
    for index in 1..4 {
        let mut object = expanded.objects[0].clone();
        object.id = format!("target-resize-{index}");
        object.position = [index as f32 * 0.08, 0.0, -index as f32 * 0.05];
        expanded.objects.push(object);
    }
    renderer.set_assets(&new_assets);
    renderer.set_scene(&expanded);
    let before = snapshot(&renderer);
    let buffers = object_buffers(&renderer);
    let materials = material_bindings(&renderer);
    let targets = target_handles(&renderer);
    let bindings = target_bindings(&renderer);
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    let revision = renderer.scene_revision();
    let pending = renderer.pending_instances.clone();
    let cursor = renderer.source_cursor;
    let indices = renderer.object_indices.clone();
    let identities = super::state::identities(&renderer);
    let table_bytes = super::state::gpu_tables(&renderer, &device, &queue);
    let texture = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture("paint");
    for _ in 0..2 {
        assert!(matches!(
            encode(&mut renderer, &device, &queue, [96, 96]),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "生产帧附件",
                requested_bytes: 110592,
                reserved_bytes,
                max_bytes,
            }) if reserved_bytes == fixed + bank + main64 + main80 && max_bytes == limit
        ));
        assert_eq!(snapshot(&renderer), before);
        assert_eq!(object_buffers(&renderer), buffers);
        assert_eq!(material_bindings(&renderer), materials);
        assert_eq!(target_handles(&renderer), targets);
        assert_eq!(target_bindings(&renderer), bindings);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            dirty
        );
        assert_eq!(renderer.scene_revision(), revision);
        assert_eq!(renderer.pending_instances, pending);
        assert_eq!(renderer.source_cursor, cursor);
        assert_eq!(renderer.object_indices, indices);
        assert_eq!(super::state::identities(&renderer), identities);
        assert_eq!(
            super::state::gpu_tables(&renderer, &device, &queue),
            table_bytes,
            "生产矩阵/材质/引用/metadata GPU字节不能在目标拒绝时变化"
        );
        assert_eq!(
            renderer
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_asset_texture("paint"),
            texture
        );
        assert_eq!(
            renderer.scene.target_budget.used_bytes(),
            fixed + bank + main64 + main80
        );
    }
    let max_chunk = renderer
        .upload_pool
        .begin(&device)
        .unwrap()
        .max_chunk_bytes();
    assert_eq!(
        renderer
            .scene
            .plan_asset_upload(&old_assets, &device, max_chunk)
            .unwrap()
            .staging_bytes(),
        0
    );
    assert!(
        renderer
            .scene
            .plan_asset_upload(&new_assets, &device, max_chunk)
            .unwrap()
            .staging_bytes()
            > 0
    );
    // before仪表只持当前80资源；丢掉仪表，避免它们影响后续生命周期判断。
    drop((before, buffers, materials, targets, bindings, texture));
    drop(held_command);
    drop(held.output);
    drop(held.hdr);
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        fixed + bank + main64 + main80,
        "最后host释放后旧64附件进入idle池，尚未实际GC所以仍收费"
    );
    assert_eq!(renderer.scene.target_pool.idle_bytes(), main64);
    let retried = encode(&mut renderer, &device, &queue, [96, 96]).unwrap();
    assert_eq!(
        renderer
            .diagnostics()
            .frame_target_memory
            .current_capacity_bytes,
        seed + 110604
    );
    assert_eq!(renderer.scene.targets.as_ref().unwrap().width, 96);
    assert_eq!(renderer.scene.targets.as_ref().unwrap().height, 96);
    let actual = retried.submit(&device, &queue);
    compare(
        "target-resize-retry-96",
        &actual,
        &fresh(&device, &queue, &expanded, &new_assets, [96, 96]),
    );
    assert_ne!(
        actual.output,
        fresh(&device, &queue, &expanded, &old_assets, [96, 96]).output
    );
    assert!(!renderer.assets_dirty);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        limit,
        "准入不足时GC实际删除旧64，随后旧80进入idle池而不提前退款"
    );
    assert_eq!(renderer.scene.target_pool.idle_bytes(), main80);
    let budget = renderer.scene.target_budget.clone();
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
}
