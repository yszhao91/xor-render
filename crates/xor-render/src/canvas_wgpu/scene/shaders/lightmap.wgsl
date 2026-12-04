// 非方向线性E/π：当前法线只影响原BRDF能量权重，不伪恢复缺失GI方向。
@group(1) @binding(40) var static_lightmap: texture_2d<f32>;
var<private> lightmap_radiance: vec3<f32>;
var<private> lightmap_active: bool;

fn initialize_lightmap(input: SceneOutput, material: MaterialParams) {
    // CAD、工具、unlit沿原路径；显式presence来自冷source/UV1/静态资格。
    lightmap_active = material.optics.w == 1.0 && (scene.light_counts.w & 4u) == 0u
        && material.flags.x < 0.5 && (input.interaction_lighting.x & 4u) == 0u;
    lightmap_radiance = vec3<f32>(0.0);
    if lightmap_active {
        let uv = input.uv.zw * material.lightmap_atlas.xy + material.lightmap_atlas.zw;
        // 一层原始HDR atlas；借真实Full环境ClampEdgeLinear，不借作者sampler。
        lightmap_radiance = textureSampleLevel(static_lightmap, environment_sampler, uv, 0.0).rgb;
    }
}

fn lightmap_preview_diffuse_weight(base: vec3<f32>, no_v: f32,
    metallic: f32, optics: SpecularSurface) -> vec3<f32> {
    if optics.enabled {
        let f = dielectric_specular_fresnel(optics, clamp(no_v, 0.0, 1.0));
        return vec3<f32>((1.0-largest_specular(f))*(1.0-metallic));
    }
    let f = fresnel_schlick(clamp(no_v, 0.0, 1.0), mix(vec3<f32>(0.04),base,metallic));
    return (vec3<f32>(1.0)-f)*(1.0-metallic);
}
