//! 准入检查固定真实空间尺度、质量和统计口径，不把fixture名称当能力完成证据。
use super::{arguments, fixture};

fn args(case: &str) -> arguments::Arguments {
    arguments::parse(
        [
            "export".into(),
            case.into(),
            format!(
                ".tmp/comparison-contract-must-not-exist-{}-{case}",
                std::process::id()
            ),
        ]
        .into_iter(),
    )
    .unwrap()
}
#[test]
fn original_cases_keep_expected_load_and_metre_scale() {
    for (name, count, lights) in [
        ("lighting-directional", 4, 1),
        ("lighting-mixed", 13, 9),
        ("instances-64", 64, 1),
        ("instances-1024", 1024, 1),
        ("material-matrix", 37, 1),
        ("lighting-spot-shadow", 5, 1),
    ] {
        let data = fixture::prepare(&args(name)).unwrap();
        assert_eq!(data.scene.objects.len(), count);
        assert_eq!(data.scene.lights.len(), lights);
        assert_eq!(
            data.scene.environment.mode,
            xor_render::canvas_scene::EnvironmentMode::Disabled
        );
        if name == "instances-1024" {
            assert_eq!(data.scene.objects[0].position, [-23.25, 0.5, -23.25]);
            assert_eq!(data.scene.objects[1023].position, [23.25, 0.5, 23.25]);
        }
        let quality = fixture::quality(name);
        assert_eq!(
            quality.scene_msaa,
            xor_render::production::SceneMsaaMode::Msaa4x
        );
        assert!(!quality.bloom.enabled);
        assert_eq!(
            quality.spatial_aa,
            xor_render::production::SpatialAaMode::Disabled
        );
    }
}
#[test]
fn normal_case_requires_actual_owner_payload() {
    assert!(fixture::prepare(&args("material-normal")).is_err());
}

#[test]
fn entire_instanced_domain_fits_real_camera_frustum() {
    use rcmg_core::{Mat4, XYZ, XYZW};
    let vector = |v: [f32; 3]| XYZ::new(v[0], v[1], v[2]);
    for name in ["instances-64", "instances-1024"] {
        let data = fixture::prepare(&args(name)).unwrap();
        let camera = data.request.view_camera.unwrap().camera;
        let view = Mat4::look_at_rh(
            vector(camera.position),
            vector(camera.target.unwrap()),
            XYZ::new(0., 1., 0.),
        );
        let projection = Mat4::perspective_rh(45.0_f32.to_radians(), 1280. / 720., 0.05, 100.);
        for object in data.scene.objects {
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        let point = vector(object.position) + XYZ::new(x, y, z);
                        let clip = projection * view * XYZW::new(point.x, point.y, point.z, 1.);
                        assert!(
                            clip.w > 0.
                                && clip.x.abs() <= clip.w
                                && clip.y.abs() <= clip.w
                                && clip.z >= 0.
                                && clip.z <= clip.w,
                            "{name} {}角点未覆盖 {clip:?}",
                            object.id
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn invalid_budget_and_unknown_case_cannot_enter_comparison() {
    for values in [
        vec!["window", "unknown", ".tmp/no-such-report"],
        vec![
            "window",
            "lighting-mixed",
            ".tmp/no-such-report",
            "--seconds",
            "NaN",
        ],
        vec![
            "window",
            "lighting-mixed",
            ".tmp/no-such-report",
            "--width",
            "0",
        ],
    ] {
        assert!(arguments::parse(values.into_iter().map(String::from)).is_err());
    }
}
#[test]
fn percentile_and_long_frame_accounting_use_all_samples() {
    let report = super::frame_statistics::distribution(vec![50., 1., 17., 2.]);
    assert_eq!(report["count"], 4);
    assert_eq!(report["p50"], 2.);
    assert_eq!(report["p95"], 50.);
    assert_eq!(report["p99"], 50.);
    assert_eq!(report["mean"], 17.5);
    assert_eq!(report["over_16_67ms"], 2);
    assert_eq!(report["over_33_33ms"], 1);
}
