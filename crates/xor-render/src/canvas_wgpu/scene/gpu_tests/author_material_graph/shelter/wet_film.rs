//! 同一片元交替放置光滑和粗糙基底，对比导出粗糙度所对应的 GGX α。
use super::*;

#[test]
#[ignore = "真实 GPU：同一处轻微降雨，粗糙材质比光滑材质保留更多的原微表面分布"]
fn wet_film_preserves_more_variance_on_coarse_surfaces() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let (mut s, assets) = floor_scene();
    // 最湿点的水位不超过 1 + 0.48 × 0.10 − 1.113 = −0.065，低于积水下沿 −0.045。
    s.environment.atmosphere.as_mut().unwrap().wetness = 0.1;
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &s, &assets);
    let mut measure = |dry: f32, tag: &str| {
        s.objects[0].material.inline_surface.roughness = dry;
        r.set_scene(&s);
        let wet = fixture::draw(&mut r, &gpu, &s, tag);
        let film = 0.09 + 0.23 * dry;
        (0..64 * 32)
            .filter(|&i| wet.id(i) != 0)
            .map(|i| {
                let bits = &wet.raw[1][i * 8 + 6..i * 8 + 8];
                let w = half::f16::from_bits(u16::from_le_bytes([bits[0], bits[1]])).to_f32();
                // 由实际读回值反演覆盖率，不依赖高度噪声和网格朝向。
                (i, (dry * dry - w * w) / (dry * dry - film * film))
            })
            .collect::<Vec<_>>()
    };
    let smooth = measure(0.36, "smooth-damp");
    let coarse = measure(0.9, "coarse-damp");
    assert!(smooth.len() > 20 && smooth.len() == coarse.len());
    for ((i, a), (j, b)) in smooth.into_iter().zip(coarse) {
        assert_eq!(i, j);
        assert!(a > 0.0 && a < 0.103 && b > 0.0, "湿润量 {i} {a}/{b}");
        assert!((b - 0.52 * a).abs() < 0.003, "覆盖率 {i} {a}/{b}");
    }
}
