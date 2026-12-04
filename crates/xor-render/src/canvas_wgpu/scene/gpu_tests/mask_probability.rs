//! AlphaHash真实生产GPU附件及独立概率/颜色参考；默认ignored等待根指定设备执行。
mod author_mask;
mod fixture;
mod shadows;
use super::*;
#[test]
#[ignore = "真实GPU：面积概率不二次乘factor/cutoff，Main/Depth/Normal/ID/Motion一致与线性颜色参考"]
fn production_mask_area_probability_real_main_aov_motion_and_linear_color() {
    let context = super::shared_surface::fixture::context(false);
    for alpha in [0u8, 32, 128, 255] {
        let (scene, assets) = fixture::source(alpha);
        let mut r = fixture::renderer(&context, &scene, &assets, 0);
        fixture::draw(&mut r, &context, &scene, &format!("area-{alpha}-warm"));
        let actual = fixture::draw(&mut r, &context, &scene, &format!("area-{alpha}-steady"));
        let id = actual
            .lookup
            .iter()
            .position(|s| s == "area-probability")
            .unwrap() as u32;
        let p = f64::from(alpha) / 255.;
        let mut covered = 0usize;
        let mut total = 0usize;
        let texel = &assets.textures[0].mips[0].rgba8;
        for i in fixture::pixels() {
            total += 1;
            let keep = actual.id(i) == id;
            let hdr = super::hdr_probe::pixel(&actual.hdr, i);
            let normal = super::hdr_probe::pixel(&actual.raw[1], i);
            if keep {
                covered += 1;
                assert!(actual.depth(i) > 0., "保留片元写真实Reverse-Z深度");
                assert!(normal[2] > 0.99 && (normal[3] - 0.55).abs() < 0.001);
                let motion = actual.motion(i);
                assert_eq!(motion[2..], [1., 1.]);
                assert!(motion[..2].iter().all(|v| v.abs() < 0.0001));
                for axis in 0..3 {
                    let expected = fixture::linear(texel[axis]) / p / 64.;
                    assert!(
                        (hdr[axis] - expected).abs() < 0.00003,
                        "实际过滤后线性除回: {alpha}/{i}/{axis}: {} != {expected}",
                        hdr[axis]
                    );
                }
            } else {
                assert_eq!(actual.id(i), 0);
                assert_eq!(actual.depth(i), 0.);
                assert_eq!(normal, [0.; 4]);
                assert_eq!(actual.motion(i), [0.; 4]);
                assert_eq!(hdr[..3], [0.; 3], "主颜色不可留下被附件丢弃的片元");
            }
        }
        if alpha == 0 {
            assert_eq!(covered, 0);
        } else if alpha == 255 {
            assert_eq!(covered, total);
        } else {
            let expected = total as f64 * p;
            let sigma = (total as f64 * p * (1. - p)).sqrt();
            assert!(
                (covered as f64 - expected).abs() <= 5. * sigma + 2.,
                "独立面积概率统计: alpha={alpha} actual={covered}/{total} expected={expected}"
            );
        }
    }
}
#[test]
#[ignore = "真实GPU：业务seed经direct/空间/重排序一致，取消未提交帧后同图重播"]
fn production_mask_area_probability_business_seed_routes_and_cancelled_frame() {
    let context = super::shared_surface::fixture::context(false);
    let (scene, assets) = fixture::source(128);
    let mut direct = fixture::renderer(&context, &scene, &assets, 0);
    fixture::draw(&mut direct, &context, &scene, "area-direct-warm");
    let reference = fixture::draw(&mut direct, &context, &scene, "area-direct");
    let mut reordered = scene.clone();
    reordered.objects.reverse();
    let mut routed = fixture::renderer(&context, &reordered, &assets, 2);
    fixture::draw(&mut routed, &context, &reordered, "area-spatial-warm");
    let actual = fixture::draw(&mut routed, &context, &reordered, "area-spatial");
    for i in fixture::pixels() {
        assert_eq!(
            super::hdr_probe::pixel(&actual.hdr, i),
            super::hdr_probe::pixel(&reference.hdr, i)
        );
        assert_eq!(actual.depth(i), reference.depth(i));
        assert_eq!(
            actual.lookup[actual.id(i) as usize],
            reference.lookup[reference.id(i) as usize]
        );
    }
    let requests = [RenderCanvasRequest {
        id: "cancel-area".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: Default::default(),
        view_camera: reordered
            .camera
            .map(|camera| crate::canvas::RenderViewCamera {
                camera,
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
    }];
    let pending =
        super::temporal_motion::capture::encode(&mut routed, &context, &requests).unwrap();
    drop(pending); // 真封套丢弃，不提交任何GPU命令或伪造完成receipt。
    let retried = fixture::draw(&mut routed, &context, &reordered, "area-after-cancel");
    for i in fixture::pixels() {
        assert_eq!(
            super::hdr_probe::pixel(&retried.hdr, i),
            super::hdr_probe::pixel(&reference.hdr, i)
        );
        assert_eq!(retried.depth(i), reference.depth(i));
    }
}
