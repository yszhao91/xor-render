// 天空盒着色器
struct VertexInput {
    @location(0) position: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
}

struct CameraUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.world_position = in.position;

    // 移除平移，只保留旋转
    var view_proj = camera.view_proj;
    view_proj[3] = vec4<f32>(0.0, 0.0, 0.0, 1.0);

    out.clip_position = view_proj * vec4<f32>(in.position, 1.0);
    out.clip_position.z = out.clip_position.w; // 确保天空盒在最远处

    return out;
}

@group(1) @binding(0)
var skybox_texture: texture_cube<f32>;

@group(1) @binding(1)
var skybox_sampler: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(skybox_texture, skybox_sampler, normalize(in.world_position));
    return color;
}
