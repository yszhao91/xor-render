//! 冷Surface库接受核心f32打包后，真实Host目标仍是最后准入Owner；portable同门。
use super::*;
use crate::shader_module::ShaderModuleTarget;
const SOURCE: &str = r#"fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
 let packed=pack2x16float(vec2f(p.roughness,0.5));
 let restored=unpack2x16float(packed);
 var s=XorSurface();s.roughness=quantizeToF16(restored.x);s.connected=4u;return s;
}"#;
#[test]
fn cold_surface_half_in_f32_still_requires_real_target_for_ir_and_portable_host() {
    let p = program(SOURCE);
    assert!(
        p.emission().is_ok(),
        "同Owner portable重验也须保f32核心能力"
    );
    let (iface, source) = host(&p);
    for portable in [false, true] {
        let result = if portable {
            link_host_wgsl(
                &p,
                &source,
                &iface.bindings,
                Default::default(),
                Default::default(),
            )
            .map(|_| ())
        } else {
            link_host(
                &p,
                &source,
                &iface.bindings,
                Default::default(),
                Default::default(),
            )
            .map(|_| ())
        };
        let error = result.unwrap_err();
        assert!(
            error.message.contains("SHADER_FLOAT16_IN_FLOAT32"),
            "{error}"
        );
    }
    let target = ShaderModuleTarget::from_naga29_bits(
        naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32.bits(),
    )
    .unwrap();
    link_host(&p, &source, &iface.bindings, target, Default::default()).unwrap();
    link_host_wgsl(&p, &source, &iface.bindings, target, Default::default()).unwrap();
    let bad = "enable f16; fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {let v:f16=0.5h;var s=XorSurface();s.roughness=f32(v);s.connected=4u;return s;}";
    assert!(native_wgsl::compile(bad, "未授权f16类型.wgsl", &Default::default()).is_err());
}
