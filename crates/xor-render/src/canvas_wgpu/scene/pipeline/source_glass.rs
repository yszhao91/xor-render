//! 在唯一base/coat/spec实际源上替换漫反射分量；各反射lobe和灯列表不另写一套。
use crate::production::SpecularAaMode;
pub(in crate::canvas_wgpu::scene) fn compose(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: SpecularAaMode,
    coated: bool,
    specular: bool,
) -> String {
    let mut source = if specular {
        super::source::shader_source_with_specular(storage, full, cascades, quality, coated)
    } else if coated {
        super::source::shader_source_with_clearcoat(storage, full, cascades, quality)
    } else {
        super::source::shader_source_with_material_quality(storage, full, cascades, quality)
    };
    source = source.replace("if material.transmission.w>0.5 {discard;}", "");
    if storage {
        source = source
            .replace(include_str!("../shaders/visibility_vertex.wgsl"), "")
            .replace(include_str!("../occlusion/shaders/seed_depth.wgsl"), "");
    }
    let marker = "    let optics=";
    assert!(source.contains(marker));
    source = source.replace(
        marker,
        "    let glass=sample_glass(input,material,uv_dx,uv_dy);
    glass_diffuse_transmission=glass.x;
    let optics=",
    );
    source = source.replace(
        "return (diffuse + specular) * radiance;",
        "return (diffuse*(1.0-glass_diffuse_transmission) + specular) * radiance;",
    );
    source = indirect_energy(&source);
    let marker = "    return vec4<f32>(encode_hdr(lit), alpha);";
    assert!(source.contains(marker));
    let coat = if coated { " * coat.attenuation" } else { "" };
    source=source.replace(marker,&format!("    lit += screen_transmission(input,material,normal,view,base,metallic,roughness,optics,glass){coat};
{marker}"));
    [
        source,
        energy(full).into(),
        include_str!("../shaders/glass_sampling.wgsl").into(),
        include_str!("../shaders/glass_transmission.wgsl").into(),
    ]
    .join("\n")
}

/// 玻璃与局部探针组合时仍只衰减漫反射一次；两者共用有限规范源变换。
pub(super) fn indirect_energy(source: &str) -> String {
    source
        .replace(
            "(1.0 - metallic) * occlusion;",
            "(1.0 - metallic) * occlusion*(1.0-glass_diffuse_transmission);",
        )
        .replace(
            "*(1.0-metallic)*occlusion;",
            "*(1.0-metallic)*occlusion*(1.0-glass_diffuse_transmission);",
        )
        .replace(
            "specular*energy+diffuse*diffuse_weight*reflectance",
            "specular*energy+diffuse*diffuse_weight*reflectance*(1.0-glass_diffuse_transmission)",
        )
        .replace(
            "* reflectance * (1.0 - metallic)\n",
            "* reflectance * (1.0 - metallic)*(1.0-glass_diffuse_transmission)\n",
        )
}

fn energy(full: bool) -> &'static str {
    if full {
        r#"fn glass_diffuse_energy(normal:vec3<f32>,view:vec3<f32>,roughness:f32,optics:SpecularSurface)->f32{
    let nv=clamp(dot(normal,view),0.0,1.0);
    if environment.intensity_max_lod_mode.z>1.5 {
        let r=clamp(roughness,0.04,1.0);let dfg=textureSampleLevel(environment_dfg,environment_sampler,vec2(nv,(r-0.04)/0.96),0.0).xy;
        var e=vec3(0.04)*dfg.x+vec3(dfg.y);if optics.enabled{e=optics.f0*dfg.x+optics.f90*dfg.y;}
        return 1.0-largest_specular(clamp(e,vec3(0.0),vec3(1.0)));
    }
    var f=fresnel_schlick(nv,vec3(0.04));if optics.enabled{f=dielectric_specular_fresnel(optics,nv);}return 1.0-largest_specular(f);
}"#
    } else {
        r#"fn glass_diffuse_energy(normal:vec3<f32>,view:vec3<f32>,roughness:f32,optics:SpecularSurface)->f32{let nv=clamp(dot(normal,view),0.0,1.0);var f=fresnel_schlick(nv,vec3(0.04));if optics.enabled{f=dielectric_specular_fresnel(optics,nv);}return 1.0-largest_specular(f);}"#
    }
}
