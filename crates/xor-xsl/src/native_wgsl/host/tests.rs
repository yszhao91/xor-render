//! CPU验证实际Surface ABI及真实绑定闭包，不把这些测试当PBR或GPU数值验收。
use super::*;
use crate::native_wgsl::{self, NativeWgslProgram};
use std::sync::Arc;
mod determinism;
mod half_in_f32;
mod imports;
const SIMPLE: &str = "fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {var s=XorSurface();s.roughness=p.roughness;s.connected=4u;return s;}";
const ANONYMOUS: &str = r#"fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    var a=modf(vec2<f32>(p.roughness,-p.roughness));var old=a;a.whole.x+=2.0;
    var values=array(a,old);values[1].fract.y=0.25;
    var f=frexp(p.roughness);f.exp+=1;
    var s=XorSurface();s.emissive=vec3<f32>(values[0].whole.x,old.whole.x,values[1].fract.y-old.fract.y);
    s.roughness=(f32(f.exp)+2.0)*0.125;s.connected=12u;return s;}"#;
fn program(source: &str) -> Arc<NativeWgslProgram> {
    native_wgsl::compile(source, "Surface-CPU.wgsl", &Default::default()).unwrap()
}
fn host(program: &NativeWgslProgram) -> (SurfaceHostInterface, String) {
    host_with_output(program, "", "vec4<f32>(s.emissive,s.roughness)")
}
fn host_with_output(
    program: &NativeWgslProgram,
    helpers: &str,
    output: &str,
) -> (SurfaceHostInterface, String) {
    let iface = host_interface(program).unwrap();
    let body = format!(
        "@fragment fn fs(@builtin(position) position:vec4<f32>)->@location(0) vec4<f32>{{var input=XorSurfaceInput();input.uv0=position.xy;var parameters=XorMaterialParameters();parameters.roughness=0.125;let s={}(input,parameters);return {output};}}",
        iface.bindings.material_bridge
    );
    let source = format!(
        "{}\n{}\n{helpers}{body}",
        native_wgsl::abi_source(),
        iface.bridge_source
    );
    (iface, source)
}
#[test]
fn ordinary_surface_uses_complete_canonical_abi_and_still_exports_portably() {
    let p = program(SIMPLE);
    assert!(p.emission().is_ok());
    let (iface, source) = host(&p);
    assert_eq!(iface.exports.material, iface.bindings.material_bridge);
    assert_eq!(iface.exports.input_uv_fields[0], "uv0");
    assert_eq!(iface.exports.surface_fields[0], "base_color");
    let linked = link_host(
        &p,
        &source,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    assert_eq!(linked.entry_points.len(), 1);
    assert!(
        !linked
            .functions
            .iter()
            .any(|(_, f)| f.name.as_ref() == Some(&iface.bindings.material_bridge))
    );
    let portable = link_host_wgsl(
        &p,
        &source,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    assert!(
        crate::shader_module::naga_core::parse(&portable, naga::valid::Capabilities::empty())
            .is_ok()
    );
}
#[test]
fn anonymous_native_ir_is_valid_even_when_portable_writer_cannot_name_mutable_results() {
    let p = program(ANONYMOUS);
    assert!(p.emission().is_err());
    let (iface, source) = host(&p);
    let linked = link_host(
        &p,
        &source,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    assert!(linked.special_types.predeclared_types.len() >= 2);
    let error = link_host_wgsl(
        &p,
        &source,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap_err();
    assert_eq!(error.kind, Kind::Unsupported);
}
#[test]
fn same_named_but_different_input_abi_is_rejected_by_real_shared_handle_identity() {
    let p = program(SIMPLE);
    let (iface, source) = host(&p);
    let bad = source
        .replace("uv0: vec2<f32>", "uv0: vec3<f32>")
        .replace("input.uv0=position.xy;", "");
    let error = link_host(
        &p,
        &bad,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap_err();
    assert_eq!(error.kind, Kind::Stage, "{error}");
    assert!(error.message.contains("共享ABI"));
}
#[test]
fn missing_bridge_and_wrong_binding_catalog_are_not_silent_zero_success() {
    let p = program(SIMPLE);
    let (mut iface, source) = host(&p);
    iface.bindings.material_bridge = "missing_bridge".into();
    assert!(
        link_host(
            &p,
            &source,
            &iface.bindings,
            Default::default(),
            Default::default()
        )
        .is_err()
    );
    let (iface, source) = host(&p);
    let limits = SurfaceHostLimits {
        max_source_bytes: source.len() + p.author_source().len() - 1,
        ..Default::default()
    };
    assert_eq!(
        link_host(&p, &source, &iface.bindings, Default::default(), limits)
            .unwrap_err()
            .kind,
        Kind::Budget
    );
}
