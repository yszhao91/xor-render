struct SkyOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> SkyOutput {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var output: SkyOutput;
    // 0..3 是原全屏，3..6 在已有不透明深度时仅绘制背景。真正远面仍由稍后的表面覆盖。
    let vertex=positions[index%3u];
    output.position = vec4<f32>(vertex, select(1.0,0.0,index>=3u), 1.0);
    output.uv = vertex * 0.5 + vec2<f32>(0.5);
    return output;
}

// 天空只取相机旋转；齐次远近差同时兼容透视、正交与无限远反向深度。
fn sky_world_direction(input: SkyOutput) -> vec3<f32> {
    let ndc = input.uv * 2.0 - vec2<f32>(1.0);
    let near = scene.ray_reconstruction_matrix * vec4<f32>(ndc, 1.0, 1.0);
    let far = scene.ray_reconstruction_matrix * vec4<f32>(ndc, 0.0, 1.0);
    return normalize(far.xyz * near.w - near.xyz * far.w);
}

// 基础程序天空：世界地平线和主方向光太阳；不是物理大气散射或IBL源。
fn default_sky(direction:vec3<f32>) -> vec3<f32> {
    let horizon = vec3<f32>(0.55, 0.68, 0.85);
    let zenith = vec3<f32>(0.07, 0.22, 0.52);
    let ground = vec3<f32>(0.06, 0.07, 0.09);
    let upper = mix(horizon, zenith, pow(max(direction.y, 0.0), 0.35));
    var color = mix(ground, upper, smoothstep(-0.04, 0.02, direction.y));
    let towards_sun = normalize(-scene.directional_direction.xyz);
    let alignment = max(dot(direction, towards_sun), 0.0);
    let disk = smoothstep(0.99994, 0.99998, alignment) * 16.0;
    let halo = pow(alignment, 256.0) * 0.25;
    color += scene.directional_radiance.xyz * (disk + halo)
        * smoothstep(-0.01, 0.01, direction.y);
    return color;
}
fn preview_sky(input:SkyOutput)->vec4<f32> {
    let direction=sky_world_direction(input);
    var color=vec3<f32>(0.0);
    if scene.sky_moon.w>0.0 {
        var eye=scene.camera_position.xyz;
        if scene.camera_position.w>0.5 {
            // 正交射线各有相同方向、不同世界起点；位移向量w=0排除近裁面平移。
            eye+=(scene.ray_reconstruction_matrix*vec4<f32>(input.uv*2.0-vec2<f32>(1.0),0.0,0.0)).xyz;
        }
        color=weather_sky(eye,direction);
    } else {color=default_sky(direction);}
    return vec4<f32>(encode_hdr(color),1.0);
}

@fragment
fn fs_cad_background(_input: SkyOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(encode_hdr(scene.canvas_clear_color.rgb), scene.canvas_clear_color.a);
}

// Legacy设备不需要环境BG；显式Disabled仍遵守视图clear色。
@fragment
fn fs_sky(input: SkyOutput) -> @location(0) vec4<f32> {
    if (scene.depth_grid.w & 7u) != 0u { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    if (scene.light_counts.w & 2u) != 0u {
        return vec4<f32>(encode_hdr(scene.canvas_clear_color.rgb), scene.canvas_clear_color.a);
    }
    return preview_sky(input);
}
