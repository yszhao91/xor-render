//! 源mip语言合同沿真实物理tail进入Main/AOV，不把私有重编号或Full当源域。
use super::*;
mod cases;
mod families;
mod fixture;
mod streaming;
mod uv;
use crate::production::MaterialTextureResidencyPolicy;

#[test]
#[ignore = "真实GPU：POT/NPOT/短链source LOD/checkedLoad/Size/Levels与Storage/Attrs全附件独立oracle"]
fn typed_python_gpu_explicit_mips_keep_source_domains_for_full_and_actual_tails() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        for tail in [false, true] {
            families::run(&context, attributes, tail);
            let (mut actual, mut assets) = fixture::input();
            let original = actual.objects[0].clone();
            actual.objects.clear();
            let mut reference = actual.clone();
            for shape in 0..3 {
                assets.textures.push(fixture::texture(shape));
                for case in 0..cases::COUNT {
                    let index = shape * cases::COUNT + case;
                    let key = format!("mip-material-{shape}-{case}");
                    fixture::add_material(&mut assets, &key, shape, &cases::source(case));
                    let mut a = original.clone();
                    a.id = format!("mip-shape{shape}-case{case}");
                    a.position = [
                        (index % 5) as f32 - 2.0,
                        1.14 - (index / 5) as f32 * 0.38,
                        0.0,
                    ];
                    a.scale = [0.35, 0.14, 1.0];
                    support::bind(&mut a, &key);
                    let mut b = a.clone();
                    let (color, r) = cases::expected(shape, case, tail);
                    fixture::oracle(&mut b, color, r);
                    actual.objects.push(a);
                    reference.objects.push(b);
                }
            }
            let policy = if tail {
                MaterialTextureResidencyPolicy::MaxDimension(4)
            } else {
                MaterialTextureResidencyPolicy::Full
            };
            let label = format!("typed-python-explicit-mips-attributes{attributes}-tail{tail}");
            let mut renderer = fixture::renderer(&context, &actual, &assets, policy);
            let observed =
                super::fixture::draw(&mut renderer, &context, &actual, &format!("{label}-actual"));
            let expected = super::fixture::reference(
                &context,
                &reference,
                &assets,
                SceneMsaaMode::Disabled,
                &format!("{label}-builtin"),
            );
            capture::equal_surface(&observed, &expected);
            support::visible(&observed, 3 * cases::COUNT);
            let firsts = (0..3)
                .map(|shape| fixture::first(&renderer, &format!("mip-source-{shape}")))
                .collect::<Vec<_>>();
            assert_eq!(firsts, vec![u32::from(tail); 3]);
            fact(
                &format!("{label}-facts"),
                serde_json::json!({"attributes":attributes,"tail":tail,"source_shapes":fixture::SHAPES,
                "first_source_mips":firsts,"visible_ids":3 * cases::COUNT,"cases_per_shape":cases::COUNT,"diagnostics":renderer.diagnostics()}),
            );
        }
    }
}
