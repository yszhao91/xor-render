// 无限远照明环境；间接项与现有相关 Smith 单散射 DFG 配套。
struct EnvironmentParameters {
    world_to_environment_x: vec4<f32>,
    world_to_environment_y: vec4<f32>,
    world_to_environment_z: vec4<f32>,
    intensity_max_lod_mode: vec4<f32>,
}

@group(2) @binding(2) var environment_diffuse: texture_cube<f32>;
@group(2) @binding(3) var environment_prefilter: texture_cube<f32>;
@group(2) @binding(4) var environment_dfg: texture_2d<f32>;
@group(2) @binding(5) var environment_sampler: sampler;
@group(2) @binding(6) var<uniform> environment: EnvironmentParameters;

fn environment_direction(direction: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(environment.world_to_environment_x.xyz, direction),
        dot(environment.world_to_environment_y.xyz, direction),
        dot(environment.world_to_environment_z.xyz, direction),
    );
}

fn indirect_environment(
    base: vec3<f32>, normal: vec3<f32>, view: vec3<f32>,
    metallic: f32, roughness: f32, occlusion: f32, optics:SpecularSurface,
) -> vec3<f32> {
    let reflectance = physical_reflectance(base);
    let mode = environment.intensity_max_lod_mode.z;
    if mode < 0.5 {
        if scene.sky_moon.w>0.0 {return weather_indirect_lighting(base,normal,view,metallic,roughness,occlusion,optics);}
        // Preview 保留此前的预览 ambient；只有 HDR 模式使用真实环境积分。
        return reflectance * (0.035 + 0.035 * max(normal.y, 0.0)) * (1.0 - metallic) * occlusion;
    }
    let strength = environment.intensity_max_lod_mode.x;
    let no_v = dot(normal, view);
    if mode < 1.5 || strength == 0.0 || no_v <= 0.0 {
        return vec3<f32>(0.0);
    }
    let r = clamp(roughness, 0.04, 1.0);
    let dfg = textureSampleLevel(
        environment_dfg, environment_sampler,
        vec2<f32>(clamp(no_v, 0.0, 1.0), (r - 0.04) / 0.96), 0.0,
    ).xy;
    let f0 = mix(vec3<f32>(0.04), reflectance, metallic);
    var energy = clamp(f0 * dfg.x + vec3<f32>(dfg.y), vec3<f32>(0.0), vec3<f32>(1.0));
    var diffuse_weight=(vec3<f32>(1.0)-energy)*(1.0-metallic);
    if optics.enabled {
        let dielectric=clamp(optics.f0*dfg.x+optics.f90*dfg.y,vec3<f32>(0.0),vec3<f32>(1.0));
        let metal=clamp(reflectance*dfg.x+vec3<f32>(dfg.y),vec3<f32>(0.0),vec3<f32>(1.0));
        energy=mix(dielectric,metal,metallic);
        diffuse_weight=vec3<f32>((1.0-largest_specular(dielectric))*(1.0-metallic));
    }
    let diffuse = textureSampleLevel(
        environment_diffuse, environment_sampler, environment_direction(normal), 0.0,
    ).rgb;
    let reflection = reflect(-view, normal);
    let specular = textureSampleLevel(
        environment_prefilter, environment_sampler, environment_direction(reflection),
        sqrt(r) * environment.intensity_max_lod_mode.y,
    ).rgb;
    // glTF 2.0.1及Khronos Sample Renderer cc27919的作者AO作用于完整IBL，
    // 包括金属反射；直接光、发光和unlit在调用方独立计算，不受此项遮蔽。
    // 保持线性radiance，最终HDR编码仍仅发生一次。
    if optics.enabled {
        return strength*(specular*energy+diffuse*diffuse_weight*reflectance)*occlusion;
    }
    return strength * (
        specular * energy
        + diffuse * (vec3<f32>(1.0) - energy) * reflectance * (1.0 - metallic)
    ) * occlusion;
}
