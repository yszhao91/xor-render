//! 公共112B及两个常量作者图经过真实主图；f64来自独立规范，不以CPU生成HDR。
use super::*;
pub(super) fn check(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let cases = [
        oracle::Case {
            extended: false,
            ..Default::default()
        },
        oracle::Case {
            ior: 2.42,
            factor: 0.3,
            color: [0.2, 1.7, 40.],
            ..Default::default()
        },
        oracle::Case {
            ior: 0.,
            factor: 0.4,
            color: [0.2, 1.5, 0.5],
            ..Default::default()
        },
        oracle::Case {
            ior: 1.,
            factor: 0.7,
            ..Default::default()
        },
        oracle::Case {
            ior: 1.8,
            color: [0.4, 1.5, 0.8],
            textured: true,
            ..Default::default()
        },
        oracle::Case {
            ior: 2.42,
            factor: 0.6,
            color: [0.8, 0.25, 1.4],
            textured: true,
            coated: true,
            ..Default::default()
        },
    ];
    for (index, case) in cases.into_iter().enumerate() {
        let (mut scene, mut assets) = super::super::normal_moments::fixture::data(payload);
        let material = &mut scene.objects[0].material;
        material.use_inline = true;
        material.inline_textures = Default::default();
        material.inline_surface = crate::production::RenderMaterialSurface {
            base_color: [0.25, 0.5, 0.75, 1.],
            metallic: case.metal,
            roughness: 0.55,
            ior: case.extended.then_some(case.ior),
            specular: case.extended.then_some(xor_asset::SpecularParameters {
                factor: case.factor,
                color: case.color,
            }),
            clearcoat: case.coated.then_some(xor_asset::ClearcoatParameters {
                factor: 0.4,
                roughness: 0.35,
                normal_scale: 1.,
            }),
            ..Default::default()
        };
        if case.textured {
            assets.textures.push(data::texture(
                "reference-factor",
                false,
                vec![0, 0, 0, 64],
                1,
                1,
            ));
            assets.textures.push(data::texture(
                "reference-color",
                true,
                vec![0, 255, 255, 255],
                1,
                1,
            ));
            material.inline_textures.specular = Some(xor_asset::MaterialSpecularTextures {
                factor: Some("reference-factor".into()),
                color: Some("reference-color".into()),
                ..Default::default()
            });
        }
        scene.lights[0].direction = [-0.4, 0., -1.];
        scene.lights[0].color = [1., 0.5, 0.25];
        let mut renderer = data::renderer(
            context,
            &scene,
            &assets,
            data::config(SpecularAaMode::Disabled, false, SceneMsaaMode::Disabled),
        );
        let actual = capture::draw(
            &mut renderer,
            context,
            &[data::request()],
            &format!("e77-independent-{index}"),
        );
        let expected = oracle::expected(case);
        let pixels = super::super::normal_moments::oracle::pixels(&actual.hdr);
        let mut worst = [0_f64; 3];
        for y in 12..36 {
            for x in 12..36 {
                for c in 0..3 {
                    let value = pixels[(y * EXTENT[0] + x) as usize][c];
                    let [low, high] = oracle::interval(expected[c]);
                    assert!(
                        (low..=high).contains(&value),
                        "E77 case={index} x={x} y={y} c={c} value={value} expected={} half=[{low},{high}]",
                        expected[c]
                    );
                    worst[c] = worst[c].max((value - expected[c]).abs());
                }
            }
        }
        super::super::image::save(&format!("e77-independent-{index}"),"reference.json",&serde_json::to_vec_pretty(&serde_json::json!({"case":format!("{case:?}"),"expected":expected,"worst":worst,"pixels":576,"scope":"Direct有限常量平面，非完整品质/性能"})).unwrap());
    }
}
