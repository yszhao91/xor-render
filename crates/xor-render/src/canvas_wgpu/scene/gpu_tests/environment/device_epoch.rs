//! 新设备必须独立Cold Cook；旧设备句柄与预算票据不能跨epoch复用。
use super::*;

#[test]
#[ignore = "真实GPU：两个Device各自冷启动、DFG/派生/bank身份隔离与最后owner退款"]
fn new_device_epoch_rebuilds_environment_without_cross_device_owners() {
    let [(first_device, first_queue), (second_device, second_queue)] = two_devices();
    // 官方Core Eq只比较同Instance Hub内的ID，不能跨两个Instance比较低位编号。
    assert_ne!(first_device, second_device);
    assert_ne!(first_queue, second_queue);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([2.0, 0.25, 10.0]), 1);
    let (mut first, scratch, first_image) =
        support::prepared(&first_device, &first_queue, &asset, "e36-epoch-first-cold");
    assert!(first.diagnostics().environment.dfg_cook_required);
    drop(scratch);
    state::settle(&mut first, &first_device, &first_queue);
    let first_outputs = first.scene.environment.test_outputs().unwrap();
    let first_bank = first.scene.environment.test_bank().unwrap();
    let first_budget = first.scene.environment.test_budget();
    assert!(first_outputs.panorama.is_none() && first_outputs.source_cube.is_none());
    assert!(
        first_outputs.projection_radiance.is_none()
            && first_outputs.projection_directions.is_none()
    );

    let (scene, assets) = fixtures::scene(&asset);
    let mut second = support::renderer(&second_device, &scene, &assets, support::config());
    let second_budget = second.scene.environment.test_budget();
    assert_eq!(second_budget.used_bytes(), 0);
    let pending =
        support::frame::encode(&mut second, &second_device, &second_queue, [64, 64]).unwrap();
    assert!(second.diagnostics().environment.cook_required);
    assert!(second.diagnostics().environment.dfg_cook_required);
    assert_eq!(
        second.diagnostics().environment.source_uploaded_bytes,
        8 * 4 * 8
    );
    let second_image = pending.submit(&second_device, &second_queue);
    support::save_frame("e36-epoch-second-cold", &second_image);
    assert_eq!(second_image, first_image);
    state::settle(&mut second, &second_device, &second_queue);
    let second_outputs = second.scene.environment.test_outputs().unwrap();
    let second_bank = second.scene.environment.test_bank().unwrap();
    for (a, b) in [
        (&first_outputs.diffuse, &second_outputs.diffuse),
        (&first_outputs.prefilter, &second_outputs.prefilter),
        (&first_outputs.dfg, &second_outputs.dfg),
        (&first_bank.diffuse, &second_bank.diffuse),
        (&first_bank.dfg, &second_bank.dfg),
    ] {
        assert_ne!(a.texture, b.texture);
        assert!(!a.lease.same_allocation(&b.lease));
    }
    assert_ne!(first_outputs.params.buffer, second_outputs.params.buffer);
    assert!(!first_outputs
        .params
        .lease
        .same_allocation(&second_outputs.params.lease));
    let second_fee = second_budget.used_bytes();
    drop(first);
    assert!(
        first_budget.used_bytes() > 0,
        "真实paired观察者仍持有旧Device资源"
    );
    assert_eq!(second_budget.used_bytes(), second_fee);
    drop(first_outputs);
    drop(first_bank);
    assert_eq!(first_budget.used_bytes(), 0);
    assert_eq!(second_budget.used_bytes(), second_fee);
    drop(second);
    assert!(second_budget.used_bytes() > 0);
    drop(second_outputs);
    drop(second_bank);
    assert_eq!(second_budget.used_bytes(), 0);
    support::save_report(
        "e36-device-epoch",
        serde_json::json!({
            "devices": 2, "cold_cooks": 2, "dfg_cooks": 2,
            "handle_comparison_domain": "same Instance Global/Hub; two fresh Adapters",
            "actual_images_equal": true, "cross_epoch_allocation_reuse": false,
            "both_last_owner_refunds": true, "logical_capacity_not_vram": true
        }),
    );
}

/// 同Instance取得两个fresh Adapter，各创建一次Device，符合公开WebGPU一次请求合同。
fn two_devices() -> [(wgpu::Device, wgpu::Queue); 2] {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    let mut previous: Option<wgpu::AdapterInfo> = None;
    std::array::from_fn(|epoch| {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("设备epoch需要两个真实Adapter请求");
        let info = adapter.get_info();
        if let Some(previous) = &previous {
            assert_eq!(info.backend, previous.backend);
            assert_eq!(
                (info.vendor, info.device, &info.name),
                (previous.vendor, previous.device, &previous.name)
            );
        }
        eprintln!(
            "E36 epoch {epoch} 真实GPU：{}，后端：{:?}",
            info.name, info.backend
        );
        previous = Some(info);
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            ..Default::default()
        }))
        .expect("设备epoch需要独立真实Device/Queue")
    })
}
