//! 五替换联合拒绝、持久Scene BG与旧host最后owner均计费；旧参数别名不重复收费。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：场景四表+bounds联合准入、旧Read与SceneBindGroup克隆最后owner收费"]
fn growth_rejects_joint_peak_until_old_host_and_binding_cache_release() {
    let (device, queue) = device(false);
    let first = planned_capacity(&device, 1);
    let second = planned_capacity(&device, 65);
    let third = planned_capacity(&device, 257);
    // 单行仍复用80B种子；second/third已由原计划计算各表物理扩容容量。
    let shared_parameters =
        std::mem::size_of::<crate::canvas_wgpu::scene::materials::MaterialParameters>() as u64;
    let shared_sampling = std::mem::size_of::<[u32; 72]>() as u64;
    let shared = shared_parameters + shared_sampling;
    let limit = second + third - shared;
    let mut renderer = renderer(&device, 1, limit);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    assert_eq!(memory(&renderer).current_capacity_bytes, first);
    assert_eq!(
        memory(&renderer).material_parameters_capacity_bytes,
        shared_parameters
    );
    let sampling = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_sampling_owners();
    assert_eq!(sampling.len(), 1);
    assert_eq!(sampling[0].0.size(), shared_sampling);
    assert_eq!(
        memory(&renderer).material_sampling_capacity_bytes,
        shared_sampling
    );
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 0);
    let held_command = held.encoder.finish();
    let old_group = renderer.scene.uniform_bind_group.clone();
    renderer.set_scene(&fixture(65));
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "scene-tables-second",
        &actual,
        &fresh(&device, &queue, &fixture(65)),
    );
    settle(&mut renderer, &device);
    let budget = budget(&renderer);
    assert_eq!(memory(&renderer).current_capacity_bytes, second);
    let current_sampling = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_sampling_owners();
    assert!(sampling[0].1.same_allocation(&current_sampling[0].1));
    drop(current_sampling);
    assert_eq!(budget.used_bytes(), first + second - shared);
    renderer.set_scene(&fixture(257));
    let before = owners(&renderer);
    let diagnostics = renderer.diagnostics().clone();
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    for _ in 0..2 {
        assert!(matches!(encode(&mut renderer, &device, &queue, [64, 64]),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "GPU场景表缓冲", requested_bytes, reserved_bytes, max_bytes,
            }) if requested_bytes == third - shared
                && reserved_bytes == first + second - shared && max_bytes == limit));
        for ((actual, lease), (old, old_lease)) in owners(&renderer).iter().zip(&before) {
            assert_eq!(actual, old);
            assert!(lease.same_allocation(old_lease));
        }
        assert_eq!(renderer.diagnostics(), &diagnostics);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            dirty
        );
        assert_eq!(budget.used_bytes(), first + second - shared);
    }
    drop(before);
    drop(held_command);
    drop((held.hdr, held.output));
    assert_eq!(
        budget.used_bytes(),
        second + 112 + 16 + 16 + 32,
        "旧Scene BG仍实际持有四表"
    );
    drop(old_group);
    assert_eq!(budget.used_bytes(), second);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "scene-tables-third",
        &actual,
        &fresh(&device, &queue, &fixture(257)),
    );
    settle(&mut renderer, &device);
    assert_eq!(budget.used_bytes(), third);
}
