//! 联合安装全部错误前置；非法输入是显式负控，不能污染正常场景或预算。
use super::*;

#[test]
#[ignore = "真实GPU：坏来源/相机/资产、错原点/scope和容量不足保留旧成功帧与预算"]
fn world_cpu_preparation_refusals_preserve_scene_assets_frame_and_quota() {
    let context = fixture::context();
    let config = fixture::config(SceneMsaaMode::Disabled, 256 << 20);
    let (local, assets) = fixture::triangle();
    let old_frame = CanvasWorldFrame::new([100_000.; 3], 1e-6).unwrap();
    let mut actual = support::renderer(&context, config);
    actual.set_assets(&assets);
    actual
        .set_world_scene(&support::world(&local, old_frame.origin()), old_frame)
        .unwrap();
    let baseline = support::capture(&mut actual, &context, "world-cpu-refusal-old");
    actual
        .set_world_workplane(old_frame.origin(), [0., 0., 1.], true)
        .unwrap();
    let target = CanvasWorldFrame::new([1_737_400., 0., 0.], 1e-6).unwrap();
    let source = support::world(&local, target.origin());
    let profile = actual
        .scene_cpu_profile()
        .unwrap()
        .for_request(CanvasGizmoMode::Hidden, target);
    let quota = profile.owner.budget.clone();
    let used = quota.used_bytes();
    let before = support::State::capture(&actual);
    for case in [
        "nan-source",
        "bad-camera",
        "changed-assets",
        "wrong-frame",
        "wrong-scope",
    ] {
        let mut candidate_source = source.clone();
        let mut candidate_assets = assets.clone();
        let mut frame = target;
        let candidate_profile = if case == "wrong-scope" {
            SceneCpuProfile::from_context(&context, config, CanvasGizmoMode::Hidden, target)
                .unwrap()
        } else {
            profile.clone()
        };
        let prepared = candidate_profile
            .prepare_world(&source, &assets, &AtomicBool::new(false))
            .unwrap();
        match case {
            "nan-source" => candidate_source.objects[0].position[0] = f64::NAN,
            "bad-camera" => {
                candidate_source.camera.as_mut().unwrap().target =
                    Some(candidate_source.camera.unwrap().position)
            }
            "changed-assets" => candidate_assets.meshes[0].revision += 1,
            "wrong-frame" => frame = old_frame,
            "wrong-scope" => {}
            _ => unreachable!(),
        }
        let result = actual.install_prepared_world_scene_cpu_with_sources(
            prepared,
            &candidate_source,
            &candidate_assets,
            frame,
        );
        assert!(result.is_err(), "正常场景不接受负控 {case}");
        eprintln!("预期负控 {case}: {}", result.unwrap_err());
        support::assert_unchanged(&actual, &before);
        assert_eq!(
            quota.used_bytes(),
            used,
            "{case} 失败后回收候选而不泄漏旧额度"
        );
        assert!(actual.take_world_cancellations().is_empty());
    }
    let mut reservation = quota.reserve(quota.limit_bytes() - used).unwrap();
    let held = reservation.lease(reservation.remaining_bytes()).unwrap();
    drop(reservation);
    assert!(profile
        .prepare_world(&source, &assets, &AtomicBool::new(false))
        .is_err());
    support::assert_unchanged(&actual, &before);
    drop(held);
    assert_eq!(quota.used_bytes(), used);
    assert_eq!(
        support::capture(&mut actual, &context, "world-cpu-refusal-still-visible"),
        baseline
    );
}
