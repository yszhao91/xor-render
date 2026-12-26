//! 原四光学资源族的唯一扩展；aniso/sheeen与AO按真实消费组合，不复制BRDF。
use crate::production::SpecularAaMode;
#[expect(
    clippy::too_many_arguments,
    reason = "原材质与实际独立照明资源族分别决定布局，不建立第二组状态authority"
)]
pub(in crate::canvas_wgpu::scene) fn compose_with_lightmaps(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: SpecularAaMode,
    family: u8,
    layers: bool,
    ao: bool,
    local_shadows: bool,
    probes: bool,
    lightmap: bool,
) -> String {
    let coat = family & 1 != 0;
    let spec = family & 2 != 0;
    let glass = family & 4 != 0;
    let mut source = if glass {
        super::source_glass::compose(storage, full, cascades, quality, coat, spec)
    } else if spec {
        super::source::shader_source_with_specular(storage, full, cascades, quality, coat)
    } else if coat {
        super::source::shader_source_with_clearcoat(storage, full, cascades, quality)
    } else {
        super::source::shader_source_with_material_quality(storage, full, cascades, quality)
    };
    if probes {
        source = super::source_probes::compose(source);
    }
    if local_shadows {
        let disabled = include_str!("../shaders/local_shadow_disabled.wgsl");
        assert_eq!(source.matches(disabled).count(), 1);
        source = source.replace(
            disabled,
            include_str!("../shaders/local_shadow_enabled.wgsl"),
        );
    }
    if ao {
        // 作者AO仍沿完整IBL；屏幕AO只乘间接层，不影响Direct/Emission/Unlit。
        source=source.replace("let occlusion = mix(1.0, sampled_occlusion, material.pbr.z);","let occlusion = mix(1.0, sampled_occlusion, material.pbr.z)*screen_ao_visibility(input.position.xy);");
        source.push_str(include_str!("../shaders/screen_ao_enabled.wgsl"));
        if !layers && !local_shadows && !probes && !glass {
            source.push_str("\n// XOR_SUN_GRID\n");
            if family == 0 && !lightmap {
                source.push_str("// XOR_OPAQUE_CLOSURE\n");
            }
        }
    }
    if lightmap {
        source =
            super::source_lightmap::apply(source, usize::from(family) | (64 * usize::from(probes)));
    }
    if !layers {
        return source;
    }
    // 绒面与各向异性材质显式沿用完整直射处理，包括已绑定清漆的组合族。
    super::material_evaluation::independent_lobes(&mut source);
    let marker = "    let occlusion =";
    assert!(source.contains(marker));
    source=source.replace(marker,"    surface_lobes=sample_surface_lobes(input,material,front,normal,uv_dx,uv_dy,world_dx,world_dy);
    let occlusion =");
    source=source.replace("let distribution = distribution_ggx(normal, half_vector, roughness);","var distribution = distribution_ggx(normal, half_vector, roughness);
    var visibility=visibility_times_cosine(ndotv,ndotl,roughness);
    if surface_lobes.strength>0.0 {distribution=anisotropic_distribution(normal,half_vector,roughness);visibility=anisotropic_visibility_cosine(normal,view,light,roughness);}");
    source = source.replace(
        "distribution * visibility_times_cosine(ndotv, ndotl, roughness) * fresnel",
        "distribution * visibility * fresnel",
    );
    // glass先修改diffuse，最终整个底层Direct进入Sheen后才被coat组合。
    source = source.replace(
        "return (diffuse + specular) * radiance;",
        "return sheen_direct((diffuse + specular)*radiance,normal,view,light,radiance);",
    );
    source=source.replace("return (diffuse*(1.0-glass_diffuse_transmission) + specular) * radiance;","return sheen_direct((diffuse*(1.0-glass_diffuse_transmission)+specular)*radiance,normal,view,light,radiance);");
    source = source.replace("fn indirect_environment(", "fn base_indirect_environment(");
    source = source.replace(
        "let reflection = reflect(-view, normal);",
        "let reflection = anisotropic_reflection(normal,view,r);",
    );
    // emission保持现规范次序；屏幕透射属于底层光学能量，沿同view Sheen缩放。
    source=source.replace("screen_transmission(input,material,normal,view,base,metallic,roughness,optics,glass)","screen_transmission(input,material,normal,view,base,metallic,roughness,optics,glass)*sheen_base_scale(clamp(dot(normal,view),0.0,1.0))");
    [source,include_str!("../shaders/surface_layer_sampling.wgsl").into(),include_str!("../shaders/anisotropy_frame.wgsl").into(),include_str!("../shaders/anisotropy_brdf.wgsl").into(),include_str!("../shaders/sheen_brdf.wgsl").into(),if full {include_str!("../shaders/sheen_lighting.wgsl")} else {include_str!("../shaders/sheen_lighting_legacy.wgsl")}.into(),"fn indirect_environment(base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,metallic:f32,roughness:f32,occlusion:f32,optics:SpecularSurface)->vec3<f32>{return sheen_indirect(base_indirect_environment(base,normal,view,metallic,roughness,occlusion,optics),normal,view,occlusion);}".into()].join("\n")
}

#[cfg(test)]
#[path = "source_surface_layers/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "source_surface_layers/local_shadow_tests.rs"]
mod local_shadow_tests;

#[cfg(test)]
#[expect(
    clippy::too_many_arguments,
    reason = "保留既有有限族源入口；新生产入口显式增加probe位"
)]
pub(in crate::canvas_wgpu::scene) fn compose(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: SpecularAaMode,
    family: u8,
    layers: bool,
    ao: bool,
    local_shadows: bool,
) -> String {
    compose_with_probes(
        storage,
        full,
        cascades,
        quality,
        family,
        layers,
        ao,
        local_shadows,
        false,
    )
}

#[cfg(test)]
#[expect(
    clippy::too_many_arguments,
    reason = "旧有限族wrapper保持Lightmap默认关闭"
)]
pub(in crate::canvas_wgpu::scene) fn compose_with_probes(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: SpecularAaMode,
    family: u8,
    layers: bool,
    ao: bool,
    local_shadows: bool,
    probes: bool,
) -> String {
    compose_with_lightmaps(
        storage,
        full,
        cascades,
        quality,
        family,
        layers,
        ao,
        local_shadows,
        probes,
        false,
    )
}
