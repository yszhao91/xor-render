//! 同生产Main/AOV/Reverse-Z的实际解析雾；原图、取消与HDR独立指数oracle。
use super::*;
use crate::canvas_scene::CanvasHeightFog;
use crate::production::RenderAlphaMode;
#[test]
#[ignore = "真实GPU：解析高度雾HDR、None、attributes/storage/visible/MDI、Surface及取消"]
fn analytic_height_fog_actual_hdr_routes_surface_and_cancelled_uniforms() {
    for attributes in [true, false] {
        let context = base::context(attributes);
        for route in if attributes {
            vec![0]
        } else {
            vec![0, 1, 2, 3]
        } {
            for perspective in [false, true] {
                let label = format!("fog-route-{attributes}-{route}-{perspective}");
                let (mut scene, _, assets) = fixture::sources(0.4, [2., 4., 8.]);
                scene
                    .objects
                    .retain(|o| o.material.inline_surface.alpha_mode != RenderAlphaMode::Blend);
                if perspective {
                    scene.camera.as_mut().unwrap().projection =
                        crate::canvas_scene::CanvasProjection::Perspective {
                            vertical_fov_degrees: 40.,
                            near: 0.1,
                            far: 10.,
                        };
                }
                let mut r = fixture::renderer(
                    &context,
                    route,
                    SceneMsaaMode::Disabled,
                    64,
                    &scene,
                    &assets,
                );
                let old = fixture::draw(&mut r, &context, &scene, &format!("{label}-none"));
                let mut fogged = scene.clone();
                fogged.environment.fog = Some(CanvasHeightFog {
                    color_linear: [4., 2., 1.],
                    attenuation_distance_m: 3.,
                    height_falloff_per_m: 0.2,
                    base_height_m: 0.,
                    start_distance_m: 0.5,
                    max_distance_m: 100.,
                    max_opacity: 1.,
                });
                r.set_scene(&fogged);
                let requests = fixture::requests(&fogged);
                let cancelled = capture::encode(&mut r, &context, &requests).unwrap();
                drop(cancelled);
                let actual = fixture::draw(&mut r, &context, &fogged, &format!("{label}-enabled"));
                assert_eq!(old.raw, actual.raw, "雾不能改变Depth/Normal/ID");
                let mut drawn = 0;
                for p in 0..64 * 32 {
                    if old.id(p) == 0 {
                        continue;
                    }
                    drawn += 1;
                    let id = &old.lookup[old.id(p) as usize];
                    let z =
                        f64::from(scene.objects.iter().find(|o| &o.id == id).unwrap().position[2]);
                    let qy = 1. - 2. * (p / 64) as f64 / 32. - 1. / 32.;
                    let (distance, first, last) = if perspective {
                        let qx = 2. * ((p % 64) as f64 + 0.5) / 64. - 1.;
                        let tan = 20_f64.to_radians().tan();
                        let x = qx * tan * 2. * (3. - z);
                        let y = qy * tan * (3. - z);
                        let length = (x * x + y * y + (3. - z).powi(2)).sqrt();
                        (length, y * 0.5 / length, y)
                    } else {
                        // 原正交near=.1/far=10；各平行射线本身高度不依赖中心眼点。
                        (10. - f64::from(old.depth(p)) * 9.9, qy * 1.4, qy * 1.4)
                    };
                    let interval = (distance - 0.5).max(0.);
                    // 独立f64 Simpson积分密度，未调用正式解析phi/分段实现。
                    let n = 128;
                    let step = 1. / f64::from(n);
                    let sample = |u: f64| (-(first + (last - first) * u).max(0.) * 0.2).exp() / 3.;
                    let mut sum = sample(0.) + sample(1.);
                    for i in 1..n {
                        sum += sample(f64::from(i) * step) * if i % 2 == 0 { 2. } else { 4. };
                    }
                    let t = (-(sum * step / 3.) * interval).exp();
                    for axis in 0..3 {
                        let half = |bytes: &[u8]| {
                            let i = p * 8 + axis * 2;
                            f64::from(
                                half::f16::from_bits(u16::from_le_bytes(
                                    bytes[i..i + 2].try_into().unwrap(),
                                ))
                                .to_f32(),
                            )
                        };
                        let before = half(&old.hdr);
                        let expected = t * before + (1. - t) * [4., 2., 1.][axis] / 64.;
                        let value = half(&actual.hdr);
                        // 前后真实RGBA16F各一次舍入；不拿屏幕sRGB拟合线性介质。
                        let bound = before.abs() * 2_f64.powi(-10)
                            + expected.abs() * 2_f64.powi(-10)
                            + 2_f64.powi(-23);
                        assert!(
                            (value - expected).abs() <= bound,
                            "attributes={attributes} route={route} p={p} axis={axis} actual={value} oracle={expected} bound={bound}"
                        );
                    }
                }
                assert!(drawn > 400, "必须实际绘制，不以清屏色通过");
                r.set_scene(&scene);
                let restored =
                    fixture::draw(&mut r, &context, &scene, &format!("{label}-restored"));
                assert_eq!(old.hdr, restored.hdr);
                assert_eq!(old.rgba, restored.rgba);
                assert_eq!(old.raw, restored.raw);
            }
        }
    }
}
