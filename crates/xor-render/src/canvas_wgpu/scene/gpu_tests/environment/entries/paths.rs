//! G组三入口/实际TBN/投影/双面；同环境与同相机保持最终HDR语义。
use super::*;

#[test]
#[ignore = "真实GPU：attributes/direct-storage/visible，镜像非均匀/TBN/双面/两view"]
fn all_production_entries_share_environment_surface_semantics() {
    let asset = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let mut baseline = Vec::new();
    for path in 0..3 {
        let (device, queue) = device_with_limits(
            false,
            (path == 0).then(|| wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }),
        );
        for (case, (scale, back, mapped)) in [
            ([1.0; 3], false, false),
            ([-1.25, 0.75, 0.5], false, true),
            ([-1.25, -0.75, 0.5], true, true),
        ]
        .into_iter()
        .enumerate()
        {
            let (mut scene, mut assets) =
                super::super::super::tangent_probe::fixture(scale, back, mapped, 1.0);
            scene.lights.clear();
            scene.environment = CanvasSceneEnvironment {
                mode: EnvironmentMode::HdrIbl,
                asset_key: Some(asset.asset_key().clone()),
                ..Default::default()
            };
            assets.environments = vec![asset.clone()];
            let mut config = support::config();
            config.gpu_visibility = path == 2;
            let mut renderer = support::renderer(&device, &scene, &assets, config);
            for perspective in [false, true] {
                if perspective {
                    scene.camera.as_mut().unwrap().projection =
                        crate::canvas_scene::CanvasProjection::Perspective {
                            vertical_fov_degrees: 40.0,
                            near: 0.1,
                            far: 10.0,
                        };
                }
                renderer.set_scene(&scene);
                let label = format!("e36-G-path{path}-case{case}-perspective{perspective}");
                let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
                    .unwrap()
                    .submit(&device, &queue);
                support::save_frame(&format!("{label}-production"), &actual);
                let mut fresh = support::renderer(&device, &scene, &assets, config);
                let expected = support::frame::encode(&mut fresh, &device, &queue, [64, 64])
                    .unwrap()
                    .submit(&device, &queue);
                support::save_frame(&format!("{label}-fresh"), &expected);
                assert_eq!(actual, expected, "同质量权威fresh必须一致");
                let index = case * 2 + usize::from(perspective);
                if path == 0 {
                    baseline.push(actual);
                } else {
                    // 单位half误差覆盖不同入口插值舍入；没有改变Cook/图像质量阈值。
                    let reference = capture::decode(&baseline[index].hdr);
                    let compared = capture::decode(&actual.hdr);
                    for (a, b) in compared.iter().zip(reference) {
                        for i in 0..3 {
                            assert!(
                                (a[i] - b[i]).abs()
                                    <= capture::half_ulp(a[i]).max(capture::half_ulp(b[i])),
                                "{label} 三入口HDR语义不同"
                            );
                        }
                    }
                }
                let mut requests = [
                    support::frame::request([32, 64]),
                    support::frame::request([32, 64]),
                ];
                requests[1].id = "第二照明视口".into();
                requests[1].rect.x = 32;
                let mut pending = support::frame::encode_requests(
                    &mut renderer,
                    &device,
                    &queue,
                    [64, 64],
                    [64, 64],
                    &requests,
                )
                .unwrap();
                pending.hdr = Some(super::super::super::target_budget::probe::draw(
                    &device,
                    &mut pending.encoder,
                    &renderer.scene.targets.as_ref().unwrap().hdr,
                    [64, 64],
                    false,
                ));
                let two = pending.submit(&device, &queue);
                support::save_frame(&format!("{label}-two-view"), &two);
                let pixels = capture::decode(&two.hdr);
                for y in 0..64 {
                    for x in 0..32 {
                        assert_eq!(
                            pixels[y * 64 + x],
                            pixels[y * 64 + x + 32],
                            "同相机两view不得串环境/视线"
                        );
                    }
                }
            }
        }
    }
}
