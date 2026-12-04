//! Xor公开路径必须直接消费RCMG规范类型；同时验证真实米制/f64与字节合同。
use rcmg_core::XYZ;

#[test]
fn xor_noise_compatibility_path_accepts_owner_options_and_returns_owner_data() {
    let options = rcmg_game::noise_texture::PerlinNoiseTextureOptions {
        width: 3,
        height: 3,
        frequency: 2.,
        octaves: 1,
        ..Default::default()
    };
    let texture: rcmg_game::noise_texture::NoiseTexture =
        xor_math::noise::generate_perlin_noise_texture(
            options,
            rcmg_game::noise_texture::NoiseTextureLimits::default(),
        )
        .unwrap();
    assert_eq!((texture.width, texture.height), (3, 3));
    assert_eq!(texture.pixels, vec![128; 9]);
}

#[test]
fn xor_ray_compatibility_path_preserves_owner_identity_f64_and_zero_ties() {
    use rcmg_geometry::ray_query::{RayQueryLimits, RayTarget3, RayTargetHit};
    let origin = XYZ::new(1e12, 0., 0.);
    let ray = xor_math::geometry::Ray3::new(origin, XYZ::new(0., 0., 7.)).unwrap();
    let targets = [
        RayTarget3::Plane {
            point: origin,
            normal: XYZ::Z,
        },
        RayTarget3::Plane {
            point: origin,
            normal: XYZ::new(0., 0., -1.),
        },
    ];
    let hits: Vec<RayTargetHit> =
        xor_math::geometry::ray_query(&ray, &targets, RayQueryLimits::default()).unwrap();
    assert_eq!(
        hits.iter().map(|hit| hit.target_index).collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(hits[0].point, origin);
    assert_eq!(hits[1].point, origin);
}
