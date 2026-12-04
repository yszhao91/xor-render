struct PostParams {
    exposure_bloom: vec4<f32>,
    inverse_size: vec4<f32>,
    options: vec4<u32>,
    // 每个物理Canvas的首末texel中心；隔离独立于AA开启状态。
    canvas_centers: vec4<f32>,
}

@group(0) @binding(0)
var source_texture: texture_2d<f32>;
@group(0) @binding(1)
var bloom_texture: texture_2d<f32>;
@group(0) @binding(2)
var linear_sampler: sampler;
@group(0) @binding(3)
var<uniform> params: PostParams;

struct FullscreenOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> FullscreenOutput {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var output: FullscreenOutput;
    output.position = vec4<f32>(positions[index], 0.0, 1.0);
    output.uv = positions[index] * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    return output;
}

fn soft_threshold(color: vec3<f32>) -> vec3<f32> {
    let brightness = max(max(color.r, color.g), color.b);
    let threshold = params.exposure_bloom.y * HDR_STORAGE_SCALE;
    let knee = params.exposure_bloom.z * HDR_STORAGE_SCALE;
    let soft = clamp((brightness - threshold + knee) / (2.0 * knee), 0.0, 1.0);
    let contribution = max(brightness - threshold, 0.0) + soft * soft * knee;
    return clamp_hdr_storage(color * contribution / max(brightness, 0.0001 * HDR_STORAGE_SCALE));
}

fn screen_uv(position: vec4<f32>) -> vec2<f32> {
    // 后处理附件与 UI Surface 同尺寸；Canvas 只是其中的子视口，
    // 因此必须用绝对片元坐标采样，不能把每个子视口重新映射到整张附件。
    return position.xy * params.inverse_size.xy;
}

fn post_sample_uv(uv: vec2<f32>) -> vec2<f32> {
    if params.options.z != 0u {
        // 每个Bloom/Tone输入tap都夹到当前view texel中心，包含AA Disabled。
        return clamp(uv, params.canvas_centers.xy * params.inverse_size.xy,
            params.canvas_centers.zw * params.inverse_size.xy);
    }
    return uv;
}

@fragment
fn fs_extract(input: FullscreenOutput) -> @location(0) vec4<f32> {
    if params.options.w != 0u { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    return vec4<f32>(
        soft_threshold(textureSample(source_texture, linear_sampler, post_sample_uv(screen_uv(input.position))).rgb),
        1.0,
    );
}

fn blur(uv: vec2<f32>, direction: vec2<f32>) -> vec3<f32> {
    let offset = direction * params.inverse_size.xy;
    var color = textureSample(source_texture, linear_sampler, post_sample_uv(uv)).rgb * 0.227027;
    color += textureSample(source_texture, linear_sampler, post_sample_uv(uv + offset * 1.384615)).rgb * 0.316216;
    color += textureSample(source_texture, linear_sampler, post_sample_uv(uv - offset * 1.384615)).rgb * 0.316216;
    color += textureSample(source_texture, linear_sampler, post_sample_uv(uv + offset * 3.230769)).rgb * 0.070270;
    color += textureSample(source_texture, linear_sampler, post_sample_uv(uv - offset * 3.230769)).rgb * 0.070270;
    return clamp_hdr_storage(color);
}

@fragment
fn fs_blur_horizontal(input: FullscreenOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(blur(screen_uv(input.position), vec2<f32>(1.0, 0.0)), 1.0);
}

@fragment
fn fs_blur_vertical(input: FullscreenOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(blur(screen_uv(input.position), vec2<f32>(0.0, 1.0)), 1.0);
}

fn tonemapped_color(uv: vec2<f32>) -> vec3<f32> {
    let isolated_uv = post_sample_uv(uv);
    let hdr = textureSample(source_texture, linear_sampler, isolated_uv).rgb;
    // 数据沿真实HDR存储单位还原，不加曝光、Bloom或显示曲线。
    if params.options.w != 0u { return clamp(hdr / HDR_STORAGE_SCALE, vec3<f32>(0.0), vec3<f32>(1.0)); }
    let bloom = textureSample(bloom_texture, linear_sampler, isolated_uv).rgb;
    let exposed = ((hdr + bloom * params.exposure_bloom.w) / HDR_STORAGE_SCALE) * exp2(params.exposure_bloom.x);
    var mapped = aces(exposed);
    if params.options.x == 1u {
        mapped = exposed / (vec3<f32>(1.0) + exposed);
    }
    return mapped;
}

@fragment
fn fs_tonemap(input: FullscreenOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(tonemapped_color(screen_uv(input.position)), 1.0);
}

@fragment
fn fs_tonemap_perceptual(input: FullscreenOutput) -> @location(0) vec4<f32> {
    // 中间附件为Unorm而非sRGB view，避免自动解码破坏感知双线性过滤。
    return vec4<f32>(aa_linear_to_srgb(tonemapped_color(screen_uv(input.position))), 1.0);
}
