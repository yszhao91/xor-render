//! 涂层固定族在原唯一base源之上组合；没有复制第二套local灯/阴影/实例算法。
use crate::production::SpecularAaMode;
pub(in crate::canvas_wgpu::scene) fn compose(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: SpecularAaMode,
) -> String {
    let mut source =
        super::source::shader_source_with_material_quality(storage, full, cascades, quality);
    // 清漆独立法线可朝向灯光，即使基底背光也必须保留遮挡查询。
    super::material_evaluation::independent_lobes(&mut source);
    // local灯的目录和衰减完全保留，只把末端BRDF换为统一层组合并传同一coat。
    source = source.replace(
        "radiance_kind:vec4<f32>,optics:SpecularSurface)->vec3<f32>",
        "radiance_kind:vec4<f32>,optics:SpecularSurface,coat:ClearcoatSurface)->vec3<f32>",
    );
    source=source.replace("return evaluate_light(base,normal,view,light,radiance_kind.rgb*range_falloff*distance_falloff*cone,metallic,roughness,optics);","return layered_light(base,normal,view,light,radiance_kind.rgb*range_falloff*distance_falloff*cone,metallic,roughness,optics,coat);");
    let local = if storage {
        include_str!("../shaders/local_lights_storage.wgsl")
    } else {
        include_str!("../shaders/local_lights_uniform.wgsl")
    };
    let layered=local.replace("metallic: f32, roughness: f32,optics:SpecularSurface) -> vec3<f32> {","metallic: f32, roughness: f32,optics:SpecularSurface,coat:ClearcoatSurface) -> vec3<f32> {")
        .replace("metallic:f32,roughness:f32,optics:SpecularSurface)->vec3<f32> {","metallic:f32,roughness:f32,optics:SpecularSurface,coat:ClearcoatSurface)->vec3<f32> {")
        .replace("scene.local_positions_range[i],scene.local_directions_cone[i],scene.local_radiance_kind[i],optics)","scene.local_positions_range[i],scene.local_directions_cone[i],scene.local_radiance_kind[i],optics,coat)")
        .replace("light.position_range,light.direction_cone,light.radiance_kind,optics)","light.position_range,light.direction_cone,light.radiance_kind,optics,coat)");
    assert!(source.contains(local));
    source = source.replace(local, &layered);
    let marker = "    let occlusion = mix(1.0, sampled_occlusion, material.pbr.z);";
    assert!(source.contains(marker));
    source=source.replace(marker,&format!("    let coat=sample_clearcoat(input,material,front,uv_dx,uv_dy,world_dx,world_dy,geometric_variance,view);\n{marker}"));
    source=source.replace("var lit = indirect_environment(base, normal, view, metallic, roughness, occlusion, optics);","var lit = layered_environment(base, normal, view, metallic, roughness, occlusion,optics,coat);")
        .replace("    lit += emissive;","    lit += emissive * coat.attenuation;")
        .replace("lit += evaluate_light(base, normal, view, directional,","lit += layered_light(base, normal, view, directional,")
        .replace("scene.directional_radiance.xyz, metallic, roughness,optics) * shadow;","scene.directional_radiance.xyz, metallic, roughness,optics,coat) * shadow;")
        .replace("lit = local_lighting(lit, input, base, normal, view, metallic, roughness,optics);","lit = local_lighting(lit, input, base, normal, view, metallic, roughness,optics,coat);");
    let variance = match quality {
        SpecularAaMode::GeometricAndTexture => {
            include_str!("../shaders/clearcoat_moment_sampling.wgsl")
        }
        SpecularAaMode::TextureFootprint => include_str!("../shaders/clearcoat_footprint.wgsl"),
        _ => {
            "fn coat_texture_normal_variance(input:SceneOutput,material:MaterialParams,actual:CoatNormalResult,dx:vec2<f32>,dy:vec2<f32>)->f32{return 0.0;}"
        }
    };
    [
        source.as_str(),
        include_str!("../shaders/clearcoat_sampling.wgsl"),
        include_str!("../shaders/clearcoat_normal_frame.wgsl"),
        variance,
        if full {
            include_str!("../shaders/clearcoat_environment.wgsl")
        } else {
            include_str!("../shaders/clearcoat_environment_legacy.wgsl")
        },
        include_str!("../shaders/clearcoat_layer.wgsl"),
    ]
    .join("\n")
}
