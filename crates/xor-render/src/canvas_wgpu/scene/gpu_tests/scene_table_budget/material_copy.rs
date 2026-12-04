//! COW源、目标和引用补丁随NoRender真实Copy重放，旧host最后owner才允许退款。
use super::{support::*, *};
use crate::{
    canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate},
    canvas_wgpu::scene::{materials::MaterialParameters, resources::buffers::plan_buffer_upload},
};

#[test]
#[ignore = "真实GPU：材质COW两端Copy与NoRender只继承实际引用补丁，最后host退款且fresh图像一致"]
fn material_cow_source_target_and_reference_copy_remain_alive_for_empty_host() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 2, 1 << 20);
    let mut scene = fixture(2);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let source = (
        renderer
            .scene
            .instance_buffers
            .material_buffer()
            .unwrap()
            .clone(),
        renderer
            .scene
            .instance_buffers
            .material_lease()
            .unwrap()
            .clone(),
    );
    let material_stride = std::mem::size_of::<MaterialParameters>();
    assert_eq!(source.0.size(), material_stride as u64);
    let limits = device.limits();
    let storage_limit = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size)
        / 4
        * 4;
    // 两行used为288B；按原扩容策略实际descriptor为512B，不把逻辑字节当物理容量。
    let target_capacity = plan_buffer_upload(
        "材质参数表",
        2 * material_stride,
        source.0.size(),
        storage_limit,
    )
    .unwrap()
    .new_capacity
    .expect("两行必须触发材质COW扩容");
    assert_eq!(
        target_capacity,
        (2 * material_stride as u64).next_power_of_two()
    );
    let budget = budget(&renderer);
    scene.objects[0].material.inline_surface.base_color = [0.8, 0.15, 0.2, 1.0];
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[0].id.clone(),
                material_surface: Some(scene.objects[0].material.inline_surface.clone()),
                ..Default::default()
            }],
        })
        .unwrap();
    let original = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let memory = memory(&renderer);
    assert_eq!(
        renderer.diagnostics().copied_material_parameter_bytes,
        material_stride as u64
    );
    assert_eq!(memory.material_parameters_capacity_bytes, target_capacity);
    assert_eq!(
        budget.used_bytes(),
        memory.current_capacity_bytes + source.0.size()
    );
    let empty = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    let held_empty = empty.encoder.finish();
    drop(original);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "scene-table-material-cow",
        &actual,
        &fresh(&device, &queue, &scene),
    );
    settle(&mut renderer, &device);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    drop(renderer);
    let actual_copy_fees = source.0.size() + target_capacity + memory.reference_capacity_bytes;
    assert_eq!(
        budget.used_bytes(),
        actual_copy_fees,
        "空host只保留COW两端和真实references补丁"
    );
    drop(source);
    assert_eq!(
        budget.used_bytes(),
        actual_copy_fees,
        "旧source还有未提交空host强owner"
    );
    drop(held_empty);
    assert_eq!(budget.used_bytes(), 0);
}
