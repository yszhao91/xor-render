//! 独立标准双轴NDF及Smith Lambda，在真实常量平面HDR逐像素核对。
use super::*;
use std::f64::consts::PI;
fn expected(strength: f32, rotation: f32) -> [f64; 3] {
    let mut l = [0.5_f64, 0.3, 1.0];
    let length = l.into_iter().map(|v| v * v).sum::<f64>().sqrt();
    l = l.map(|v| v / length);
    let h_len = (l[0] * l[0] + l[1] * l[1] + (1. + l[2]).powi(2)).sqrt();
    let h = [l[0] / h_len, l[1] / h_len, (1. + l[2]) / h_len];
    let (s, c) = f64::from(rotation).sin_cos();
    let t = [c, s, 0.];
    let b = [-s, c, 0.];
    let dot = |a: [f64; 3], b: [f64; 3]| a.into_iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let alpha = f64::from(0.45_f32).powi(2);
    let at = alpha + (1. - alpha) * f64::from(strength).powi(2);
    let ab = alpha;
    let d = 1.
        / (PI
            * at
            * ab
            * (dot(t, h).powi(2) / at.powi(2) + dot(b, h).powi(2) / ab.powi(2) + h[2].powi(2))
                .powi(2));
    let lambda =
        ((1. + ((at * dot(t, l)).powi(2) + (ab * dot(b, l)).powi(2)) / l[2].powi(2)).sqrt() - 1.)
            / 2.;
    let ggx_cosine = d / (4. * (1. + lambda));
    [0.25_f32, 0.5, 0.75].map(|base| {
        let base = f64::from(base);
        let metal = f64::from(0.35_f32);
        let f0 = 0.04 * (1. - metal) + base * metal;
        let f = f0 + (1. - f0) * (1. - h[2]).powi(5);
        ((1. - f) * (1. - metal) * base * l[2] / PI + ggx_cosine * f) / 64.
    })
}
pub(super) fn check(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (mut scene, mut assets) = super::super::clearcoat::data::data(payload);
    assets.normal_statistics.clear();
    let m = &mut scene.objects[0].material;
    m.inline_surface.clearcoat = None;
    m.inline_textures = Default::default();
    m.inline_surface.base_color = [0.25, 0.5, 0.75, 1.];
    m.inline_surface.metallic = 0.35;
    m.inline_surface.roughness = 0.45;
    scene.lights[0].direction = [-0.5, -0.3, -1.];
    let request = fixture::request();
    let mut previous = None;
    for (index, (strength, rotation)) in [(0.0, 0.0), (0.7, 0.0), (0.7, 1.5707964)]
        .into_iter()
        .enumerate()
    {
        scene.objects[0].material.inline_surface.anisotropy =
            Some(xor_asset::AnisotropyParameters { strength, rotation });
        let mut renderer =
            fixture::renderer(context, &scene, &assets, false, SceneMsaaMode::Disabled);
        let actual = capture::draw(
            &mut renderer,
            context,
            &request,
            &format!("e80-aniso-golden-{index}"),
        );
        let expected = expected(strength, rotation);
        let pixels = oracle::pixels(&actual.hdr);
        for y in 16..32 {
            for x in 16..32 {
                for channel in 0..3 {
                    let v = pixels[y * 48 + x][channel];
                    // 独立f64参考加固定f32运算界和binary16相邻值；不按失败调整。
                    let bound =
                        256. * f64::from(f32::EPSILON) * (expected[channel].abs() + 1. / 64.)
                            + expected[channel].abs() / 1024.
                            + 2_f64.powi(-24);
                    assert!(
                        (v - expected[channel]).abs() <= bound,
                        "E80 case={index}, {x},{y}, c={channel}, actual={v}, f64={}",
                        expected[channel]
                    );
                }
            }
        }
        if strength == 0. {
            scene.objects[0].material.inline_surface.anisotropy = None;
            renderer.set_scene(&scene);
            let absent = capture::draw(&mut renderer, context, &request, "e80-aniso-zero-original");
            capture::equal(&actual, &absent);
        } else if let Some(old) = &previous {
            assert_ne!(actual.hdr, *old, "独立两轴旋转必须实际改变高光");
        }
        previous = Some(actual.hdr);
        super::super::image::save(&format!("e80-aniso-golden-{index}"),"reference.json",
            &serde_json::to_vec_pretty(&serde_json::json!({"expected":expected,"scope":"常量平面f64双轴GGX解析参考，非性能/全品质"})).unwrap());
    }
}
