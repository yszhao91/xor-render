//! 用实际requested Limits验证force提前拒绝；纯计划的票据也不能被换mode绕过。
use super::*;
use crate::canvas_wgpu::scene::environment::{EnvironmentPlanInputs, EnvironmentPlanningBase};

#[test]
#[ignore = "真实GPU：合作storage1023/1024与dispatch31/32，拒绝无副作用且Serial仍合法"]
fn cooperative_force_respects_real_device_limits_and_resource_ownership() {
    let asset = fixtures::analytic(8, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    for (case, limits, supported) in [
        (
            "storage1023",
            wgpu::Limits {
                max_compute_workgroup_storage_size: 1023,
                ..Default::default()
            },
            false,
        ),
        (
            "storage1024",
            wgpu::Limits {
                max_compute_workgroup_storage_size: 1024,
                ..Default::default()
            },
            true,
        ),
        (
            "dispatch31",
            wgpu::Limits {
                max_compute_workgroups_per_dimension: 31,
                ..Default::default()
            },
            false,
        ),
        (
            "dispatch32",
            wgpu::Limits {
                max_compute_workgroups_per_dimension: 32,
                ..Default::default()
            },
            true,
        ),
    ] {
        let (device, queue) = device_with_limits(false, Some(limits.clone()));
        assert_eq!(device.limits(), limits);
        let mut renderer = support::renderer_unforced(&device, &scene, &assets, support::config());
        let before = renderer.scene.environment.stats();
        let invalid = renderer
            .scene
            .environment
            .test_force_diffuse_workgroup_lanes(42)
            .unwrap_err();
        assert_eq!(renderer.scene.environment.stats(), before);
        assert!(renderer.scene.environment.test_bank().is_none());
        assert!(renderer.scene.environment.test_outputs().is_none());
        let result = renderer
            .scene
            .environment
            .test_force_diffuse_workgroup_lanes(64);
        let force_error = result.as_ref().err().map(ToString::to_string);
        support::save_report(
            &format!("e37-force-{case}-admission"),
            serde_json::json!({
                "actual_device_limits":format!("{:?}",device.limits()),"cooperative_supported":supported,
                "invalid_lane_error":invalid.to_string(),"cooperative_force_error":force_error,
                "before":before,"after":renderer.scene.environment.stats(),
                "actual_bank_created":renderer.scene.environment.test_bank().is_some(),
                "actual_HDR_created":renderer.scene.environment.test_outputs().is_some(),
            }),
        );
        assert_eq!(result.is_ok(), supported);
        assert_eq!(
            renderer.scene.environment.stats(),
            before,
            "force不分配或改变本帧事实"
        );
        let lanes = if supported {
            64
        } else {
            assert!(matches!(
                result,
                Err(CanvasRenderError::UnsupportedGpuEnvironment { .. })
            ));
            renderer
                .scene
                .environment
                .test_force_diffuse_workgroup_lanes(1)
                .unwrap();
            1
        };
        assert!(renderer
            .scene
            .environment
            .test_force_diffuse_workgroup_lanes(1)
            .is_err());
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        mode(&renderer, lanes);
        let mut fresh = forced(&device, &scene, &assets, lanes);
        let expected = support::frame::encode(&mut fresh, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame(&format!("e37-force-{case}-actual"), &actual);
        support::save_frame(&format!("e37-force-{case}-fresh"), &expected);
        assert_eq!(actual, expected);
        state::settle(&mut renderer, &device, &queue);
        let frozen = state::Frozen::new(&renderer);
        assert!(renderer
            .scene
            .environment
            .test_force_diffuse_workgroup_lanes(if lanes == 64 { 1 } else { 64 })
            .is_err());
        frozen.assert_unchanged(&renderer);
        mode(&renderer, lanes);
    }
    let (device, queue) = device(false);
    let mut renderer = support::renderer_unforced(&device, &scene, &assets, support::config());
    let plan = renderer
        .scene
        .environment
        .plan(EnvironmentPlanInputs {
            environment_replay: Default::default(),
            assets: &assets.environments,
            input: &scene.environment,
            has_renderable_views: true,
            max_chunk_bytes: 65536,
            base: EnvironmentPlanningBase::Current,
        })
        .unwrap();
    let account = renderer.scene.environment.test_budget();
    assert_eq!(account.used_bytes(), plan.new_capacity_bytes);
    assert!(account.used_bytes() > 0);
    assert!(renderer.scene.environment.test_outputs().is_none());
    let charged = account.used_bytes();
    assert!(renderer
        .scene
        .environment
        .test_force_diffuse_workgroup_lanes(64)
        .is_err());
    assert_eq!(account.used_bytes(), charged);
    assert!(renderer.scene.environment.test_bank().is_none());
    drop(plan);
    assert_eq!(account.used_bytes(), 0);
    renderer
        .scene
        .environment
        .test_force_diffuse_workgroup_lanes(64)
        .unwrap();
    let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e37-force-reservation-refund-retry", &actual);
    mode(&renderer, 64);
}
