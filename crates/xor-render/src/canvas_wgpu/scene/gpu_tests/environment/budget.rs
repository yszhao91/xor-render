//! 生产fallback/冷包预算差1B、共同暂存晚拒绝与旧配对句柄保持。
use super::*;
use crate::canvas_scene::{CanvasSceneEnvironment, EnvironmentMode};

fn reject(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> CanvasRenderError {
    match support::frame::encode(renderer, device, queue, [64, 64]) {
        Err(error) => error,
        Ok(_) => panic!("此输入必须在commit之前拒绝"),
    }
}

#[test]
#[ignore = "真实GPU：环境银行119拒绝/120B真黑Cube与零DFG，immutable首Queue初始化"]
fn fallback_bank_one_byte_admission_has_real_initialized_resources() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([1.0; 3]), 1);
    let (mut scene, assets) = fixtures::scene(&asset);
    scene.environment = CanvasSceneEnvironment::default();
    for limit in [119, 120] {
        let mut config = support::config();
        config.environment_budget_bytes = limit;
        let mut renderer = support::renderer(&device, &scene, &assets, config);
        let account = renderer.scene.environment.test_budget();
        assert_eq!((account.used_bytes(), account.limit_bytes()), (0, limit));
        if limit == 119 {
            let error = reject(&mut renderer, &device, &queue);
            assert!(matches!(
                error,
                CanvasRenderError::GpuResourceBudgetExceeded {
                    resource: "环境照明资源",
                    ..
                }
            ));
            assert!(renderer.scene.environment.test_bank().is_none());
            assert_eq!(account.used_bytes(), 0);
            assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
            continue;
        }
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame("e36-bank120-production", &actual);
        state::settle(&mut renderer, &device, &queue);
        let bank = renderer.scene.environment.test_bank().unwrap();
        assert_eq!(account.used_bytes(), 120);
        assert_eq!(bank.diffuse.texture, bank.prefilter.texture);
        assert!(bank.diffuse.lease.same_allocation(&bank.prefilter.lease));
        assert_eq!(
            (
                bank.diffuse.lease.bytes(),
                bank.dfg.lease.bytes(),
                bank.params.lease.bytes()
            ),
            (48, 8, 64)
        );
        let cube = capture::cube(&bank.diffuse, 0, &device, &queue, "e36-bank120-real-black");
        for p in cube.faces.iter().flat_map(|face| &face.pixels) {
            assert_eq!(p[..3], [0.0; 3]);
        }
        let dfg = capture::read(&bank.dfg, 0, 0, &device, &queue, "e36-bank120-real-dfg");
        assert_eq!(dfg.pixels.len(), 1);
        assert_eq!(dfg.pixels[0][..3], [0.0; 3]);
        drop(renderer);
        assert_eq!(
            account.used_bytes(),
            120,
            "仪表是实际句柄拥有者，不能提前退款"
        );
        drop(bank);
        assert_eq!(account.used_bytes(), 0);
    }
}

#[test]
#[ignore = "真实GPU：V2默认HDR完整冷包12992664额度差1B拒绝/精确成功/Ready退scratch"]
fn hdr_cold_capacity_rejects_one_byte_before_any_publication() {
    let (device, queue) = device(false);
    assert_eq!(device.limits().min_uniform_buffer_offset_alignment, 256);
    let asset = fixtures::analytic(1024, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    // 从独立的真实格式/尺寸定义求完整容量；不调用生产layout以镜像同源结果。
    let mip_cube = |size: u32| -> u64 {
        (0..=size.ilog2())
            .map(|level| u64::from(size >> level).pow(2) * 6 * 8)
            .sum()
    };
    let required = 1024_u64 * 512 * 8
        + mip_cube(256)
        + 2 * 32_u64 * 32 * 6 * 16
        + 32 * 32 * 6 * 8
        + mip_cube(256)
        + 128 * 128 * 8
        + 64
        + 128 * 256
        + 120;
    assert_eq!(required, 12_992_664);
    for limit in [required - 1, required] {
        let mut config = support::config();
        config.environment_budget_bytes = limit;
        let mut renderer = support::renderer(&device, &scene, &assets, config);
        let account = renderer.scene.environment.test_budget();
        if limit < required {
            assert!(matches!(
                reject(&mut renderer, &device, &queue),
                CanvasRenderError::GpuResourceBudgetExceeded {
                    resource: "环境照明资源",
                    ..
                }
            ));
            assert!(renderer.scene.environment.test_outputs().is_none());
            assert!(renderer.scene.environment.test_bank().is_none());
            assert_eq!(account.used_bytes(), 0);
            assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
            assert!(renderer.environment_source_dirty && renderer.environment_params_dirty);
        } else {
            let pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
            assert_eq!(account.used_bytes(), required);
            assert_eq!(renderer.diagnostics().environment.recipe_count, 128);
            let actual = pending.submit(&device, &queue);
            support::save_frame("e36-cold-exact-admit", &actual);
            state::settle(&mut renderer, &device, &queue);
            assert!(renderer.scene.environment.stats().ready);
            assert_eq!(
                renderer
                    .scene
                    .environment
                    .stats()
                    .memory
                    .current_scratch_capacity_bytes,
                0
            );
            assert_eq!(account.used_bytes(), 4_374_576 + 120);
            let expected = state::fresh(&device, &queue, &scene, &assets, config);
            support::save_frame("e36-cold-exact-fresh", &expected);
            assert_eq!(actual, expected);
            drop(renderer);
            assert_eq!(account.used_bytes(), 0);
        }
    }
}

#[test]
#[ignore = "真实GPU：旧环境就绪后HDR+场景联合暂存拒绝，所有Reservation退款/句柄不发布"]
fn shared_staging_rejection_does_not_publish_environment_or_scene() {
    let (device, queue) = device(false);
    let old = fixtures::analytic(8, fixtures::Field::Constant([0.25; 3]), 1);
    let (scene, mut assets) = fixtures::scene(&old);
    let mut config = support::config();
    config.upload_staging_budget_bytes = 65536;
    let mut renderer = support::renderer(&device, &scene, &assets, config);
    support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    state::settle(&mut renderer, &device, &queue);
    let snapshot = state::Frozen::new(&renderer);
    let account = renderer.scene.environment.test_budget();
    let used = account.used_bytes();
    let new = fixtures::analytic(256, fixtures::Field::Constant([2.0; 3]), 2);
    assets.environments = vec![new];
    renderer.set_assets(&assets);
    let mut changed = scene.clone();
    changed.objects[0].position[0] = 0.05;
    renderer.set_scene(&changed);
    for _ in 0..2 {
        assert!(matches!(
            reject(&mut renderer, &device, &queue),
            CanvasRenderError::UploadBudgetExceeded { .. }
        ));
        snapshot.assert_unchanged(&renderer);
        assert_eq!(account.used_bytes(), used);
        assert!(renderer.environment_source_dirty);
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    }
    assets.environments = vec![old];
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    let expected = state::fresh(&device, &queue, &scene, &assets, config);
    support::save_frame("e36-staging-reject-retry", &actual);
    support::save_frame("e36-staging-reject-fresh", &expected);
    assert_eq!(actual, expected);
    drop(snapshot);
}

#[test]
#[ignore = "真实GPU：合法旧采样8tex profile Preview/Disabled，HDR纯拒绝"]
fn legacy_sampling_profile_rejects_hdr_without_creating_environment_resources() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_sampled_textures_per_shader_stage: 8,
            ..Default::default()
        }),
    );
    let asset = fixtures::analytic(8, fixtures::Field::Constant([2.0; 3]), 1);
    let (mut scene, assets) = fixtures::scene(&asset);
    scene.environment = CanvasSceneEnvironment::default();
    let mut renderer = support::renderer_unforced(&device, &scene, &assets, support::config());
    for mode in [EnvironmentMode::Preview, EnvironmentMode::Disabled] {
        scene.environment.mode = mode;
        renderer.set_scene(&scene);
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame(&format!("e36-legacy-{mode:?}"), &actual);
        if mode == EnvironmentMode::Disabled {
            assert_eq!(support::center(&actual), [0.0; 3]);
        }
    }
    let old = renderer.scene.environment.test_budget().used_bytes();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(asset.asset_key().clone());
    renderer.set_scene(&scene);
    assert!(matches!(
        reject(&mut renderer, &device, &queue),
        CanvasRenderError::UnsupportedGpuEnvironment { .. }
    ));
    assert_eq!(renderer.scene.environment.test_budget().used_bytes(), old);
    assert!(renderer.scene.environment.test_outputs().is_none());
    support::save_report(
        "e37-legacy-profile-unforced",
        serde_json::json!({
            "test_mode_forced":false,"cooperative_cook_not_evaluated":true,
            "actual_device_limits":format!("{:?}",device.limits()),"held_environment_bytes":old,
        }),
    );
}
