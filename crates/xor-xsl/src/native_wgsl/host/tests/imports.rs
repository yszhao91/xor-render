//! wrapper原本不在host入口闭包，必须被显式保留后通过双向真实函数绑定变得可达。
use super::*;
use crate::{
    MaterialParameterDeclaration as D, MaterialParameterInterface as I, MaterialParameterValue as V,
};
#[test]
fn named_parameter_wrapper_root_keeps_actual_uniform_load_in_final_entry() {
    let interface = Arc::new(I::new(vec![D::new("gain".into(), V::F32(0.5)).unwrap()]).unwrap());
    let symbol = interface.declarations()[0].native_symbol();
    let source = SIMPLE.replace("p.roughness;", &format!("{symbol}(p);"));
    let p = native_wgsl::compile(
        &source,
        "Surface-parameter.wgsl",
        &native_wgsl::NativeWgslOptions {
            interface,
            ..Default::default()
        },
    )
    .unwrap();
    let (iface, mut host) = host(&p);
    assert_eq!(iface.bindings.parameters.len(), 1);
    let binding = &iface.bindings.parameters[0];
    host.push_str(&format!("@group(0) @binding(0) var<uniform> real_gain:vec4<f32>; fn {}(p:XorMaterialParameters)->f32{{return real_gain.x;}}",binding.name));
    let linked = link_host(
        &p,
        &host,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let info =
        crate::shader_module::naga_core::validate(&linked, naga::valid::Capabilities::empty())
            .unwrap();
    let handle = linked
        .global_variables
        .iter()
        .find(|(_, g)| g.name.as_deref() == Some("real_gain"))
        .unwrap()
        .0;
    assert!(!info.get_entry_point(0)[handle].is_empty());
    assert!(
        linked
            .functions
            .iter()
            .any(|(_, f)| f.name.as_ref() == Some(&binding.name))
    );
    let mut wrong = iface.bindings.clone();
    wrong.parameters[0].value_type = crate::MaterialParameterType::U32;
    assert!(link_host(&p, &host, &wrong, Default::default(), Default::default()).is_err());
}
#[test]
fn texture_wrapper_root_keeps_real_image_and_sampler_through_author_call() {
    let source = r#"fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
        let v=xsl_sample_0(input,input.uv0,vec2<f32>(0.1,0.0),vec2<f32>(0.0,0.1),1u);
        var s=XorSurface();s.emissive=v.rgb;s.connected=8u;return s;}"#;
    let p = program(source);
    let (iface, mut host) = host(&p);
    assert_eq!(iface.bindings.textures.len(), 1);
    let name = &iface.bindings.textures[0].name;
    host.push_str(&format!("@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var image_sampler:sampler; fn {name}(input:XorSurfaceInput,uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,custom:u32)->vec4<f32>{{return textureSampleGrad(image,image_sampler,uv,dx,dy);}}"));
    let linked = link_host(
        &p,
        &host,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let info =
        crate::shader_module::naga_core::validate(&linked, naga::valid::Capabilities::empty())
            .unwrap();
    assert_eq!(linked.global_variables.len(), 2);
    for (handle, _) in linked.global_variables.iter() {
        assert!(!info.get_entry_point(0)[handle].is_empty());
    }
    assert!(
        linked
            .functions
            .iter()
            .any(|(_, f)| f.name.as_ref() == Some(name))
    );
}
