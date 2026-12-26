//! 实际32族来源的集中CPU/Naga门；不以源码校验代替真实GPU图像。
use super::compose;
use crate::production::SpecularAaMode as Q;
use wgpu::naga::{self, TypeInner};

fn validate(source: &str) -> naga::Module {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    module
}
fn span(m: &naga::Module, name: &str) -> u32 {
    let (_, t) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some(name))
        .unwrap();
    let TypeInner::Struct { span, .. } = t.inner else {
        panic!("结构体ABI")
    };
    span
}
fn binding(m: &naga::Module, group: u32, binding: u32) -> bool {
    m.global_variables
        .iter()
        .any(|(_, g)| g.binding == Some(naga::ResourceBinding { group, binding }))
}

#[test]
fn e80_actual_surface_layer_shader_families_preserve_abi_and_uniform_derivatives() {
    for storage in [false, true] {
        for quality in [Q::Disabled, Q::GeometricAndTexture, Q::TextureFootprint] {
            for family in 0..8 {
                let source = compose(storage, true, true, quality, family, true, true, false);
                let m = validate(&source);
                assert_eq!(span(&m, "MaterialParams"), 224);
                assert_eq!(
                    u64::from(span(&m, "SceneParams")),
                    crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
                );
                assert_eq!(span(&m, "SurfaceLayerSampling"), 176);
                for b in 33..40 {
                    assert!(binding(&m, 1, b));
                }
                for b in [8, 9, 10] {
                    assert!(binding(&m, 2, b));
                }
                assert!(source.contains("const INDEPENDENT_LIGHT_LOBES = true;"));
                let fs = source.split("fn fs_scene(").nth(1).unwrap();
                assert!(
                    fs.find("let uv_dx = dpdx").unwrap()
                        < fs.find("let material = load_material").unwrap()
                );
                assert!(
                    fs.find("apply_alpha_mask(material, coverage)").unwrap()
                        < fs.find("let deposition = weather_deposition").unwrap()
                );
                // 光学层取湿润后的法线及预先生成的梯度，不能在 discard 后求导。
                assert!(
                    fs.find("normal = weather_ripple").unwrap()
                        < fs.find("surface_lobes=sample_surface_lobes(input,material,front,normal,uv_dx,uv_dy,world_dx,world_dy)").unwrap()
                );
                assert!(
                    !include_str!("../../shaders/surface_layer_sampling.wgsl").contains("dpdx(")
                );
                assert!(source.contains("sheen_direct("));
                assert!(source.contains("anisotropic_visibility_cosine("));
                assert!(source.contains("textureDimensions(sheen_energy).x==128u"));
                if family & 1 != 0 && quality == Q::GeometricAndTexture {
                    assert!(
                        binding(&m, 1, 21) && binding(&m, 1, 22),
                        "coat仍消费独立双统计"
                    );
                }
            }
        }
        // 原材质无扩层/无AO时逐字节保持旧来源；低设备aniso族不偷偷绑定Charlie。
        assert_eq!(
            compose(storage, true, false, Q::Disabled, 0, false, false, false),
            super::super::source::shader_source_with_material_quality(
                storage,
                true,
                false,
                Q::Disabled
            )
        );
        let legacy = validate(&compose(
            storage,
            false,
            false,
            Q::Disabled,
            0,
            true,
            false,
            false,
        ));
        assert!(!binding(&legacy, 2, 8) && !binding(&legacy, 2, 9) && !binding(&legacy, 2, 10));
        let ao = validate(&compose(
            storage,
            true,
            false,
            Q::Disabled,
            0,
            false,
            true,
            false,
        ));
        assert!(binding(&ao, 2, 10));
        assert!(!binding(&ao, 1, 33) && !binding(&ao, 2, 8));
    }
}
