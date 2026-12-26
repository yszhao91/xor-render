// 网格在世界空间随风和下落速度平移。相机只决定可见格子范围，转头不会带着雨滴旋转。
struct PrecipVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) world:vec3<f32>,
}

fn precip_hash(key: u32) -> u32 {
    var x = key;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return x ^ (x >> 16u);
}

fn precip_unit(key: u32) -> f32 {
    return f32(precip_hash(key) >> 8u) / 16777216.0;
}

@vertex fn vs_precipitation(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> PrecipVertex {
    let snow = instance >= 8192u;
    let id = instance % 2048u;
    let strength = select(scene.weather_surface.x, scene.weather_surface.y, snow);
    // 米、米/秒；雪片比雨滴下落慢，运行时仅使用同一模拟时钟。
    let seconds = scene.shader_frame.x;
    let fall = select(9.0, 1.15, snow);
    let velocity = vec3<f32>(scene.cloud_wind.x, -fall, scene.cloud_wind.y);
    // 水平 1.5 米整除共享风场的 614400 米周期。
    let spacing = vec3<f32>(1.5, 2.1, 1.5);
    let eye = scene.camera_position.xyz;
    let lattice_eye = (eye + vec3<f32>(scene.cloud_wind.z,seconds * fall,scene.cloud_wind.w)) / spacing;
    let relative = vec3<i32>(i32(id % 16u)-8, i32((id / 16u) % 8u)-4, i32(id / 128u)-8);
    let raw_cell = vec3<i32>(floor(lattice_eye)) + relative;
    let horizontal = ((raw_cell.xz % 409600) + 409600) % 409600;
    let cell = bitcast<vec3<u32>>(vec3<i32>(horizontal.x,raw_cell.y,horizontal.y));
    let key = precip_hash(cell.x ^ precip_hash(cell.y + 1907u*(instance/2048u)) ^ precip_hash(cell.z+8531u));
    let uv = array<vec2<f32>, 6>(vec2<f32>(-1,-1),vec2<f32>(1,-1),vec2<f32>(-1,1),vec2<f32>(-1,1),vec2<f32>(1,-1),vec2<f32>(1,1))[vertex];
    if precip_unit(key) >= strength {
        return PrecipVertex(vec4<f32>(0,0,-1,1), uv, vec4<f32>(0), vec3<f32>(0));
    }
    let jitter = vec3<f32>(precip_unit(key+1u), precip_unit(key+2u), precip_unit(key+3u));
    var delta = (vec3<f32>(relative) + jitter - fract(lattice_eye)) * spacing;
    if snow {
        let phase = 6.283185 * jitter.z + seconds;
        delta += vec3<f32>(sin(phase), 0.0, cos(phase*0.83 + jitter.x)) * 0.19;
    }
    let range = length(delta);
    let ray = delta / max(range, 0.0001);
    // 风雪沿速度投影拖尾。弱风时保留圆雪片，强风对应约 1/120 秒曝光。
    let gust = select(0.0,smoothstep(2.5,6.0,length(velocity.xz))*strength,snow);
    let axis = select(normalize(velocity),vec3<f32>(0,1,0),snow && gust==0.0);
    let cross_axis = cross(ray,axis);
    var side = vec3<f32>(1,0,0);
    if dot(cross_axis,cross_axis)>0.000001 {side=normalize(cross_axis);}
    let along = cross(side,ray);
    // 雨滴直径约2–4.5毫米，雪片约7–16毫米。按实际相机投影抗锯齿，
    // 小于一个像素的投影扩大栅格覆盖，并按原始覆盖率降低透明度。
    let physical = select(0.0016,0.006,snow)*(0.6 + 0.8*jitter.x);
    let center = scene.view_projection*vec4<f32>(eye+delta,1);
    if center.w < 0.0001 {return PrecipVertex(vec4<f32>(0,0,-1,1), uv, vec4<f32>(0), vec3<f32>(0));}
    let projected_side = scene.view_projection*vec4<f32>(side,0);
    let pixels_per_m = length((projected_side.xy-center.xy/center.w*projected_side.w)*scene.viewport_rect.zw)/(2.0*center.w);
    let half_width = max(physical,0.55/max(0.001,pixels_per_m));
    let coverage = physical / half_width;
    // 近雨滴按约 0.01 s 的曝光投影，迎面落下时只留下短小亮点。
    let projected_speed=length(cross(ray,velocity));
    let rain_length=max(half_width,projected_speed*(0.004+0.002*jitter.y));
    let half_length = select(rain_length,half_width+gust*min(projected_speed,12.0)/240.0,snow);
    let world = eye + delta + side * (uv.x * half_width) + along * (uv.y * half_length);
    // 六面边缘均淡出，改变相机所属格时没有突现平面；近裁剪处也淡出。
    let box_edge = max(max(abs(delta.x)/10.0,abs(delta.z)/10.0),abs(delta.y)/6.0);
    let fade = (1.0-smoothstep(0.8,1.0,box_edge))*smoothstep(0.12,0.50,range);
    let daylight = clamp(dot(scene.directional_radiance.xyz,vec3<f32>(0.2126,0.7152,0.0722)),0.0,4.0);
    let color = select(vec3<f32>(0.68,0.78,0.88),vec3<f32>(0.92,0.95,1.0),snow) * (0.06+daylight);
    return PrecipVertex(scene.view_projection*vec4<f32>(world,1.0),uv,vec4<f32>(encode_hdr(color),fade*coverage*select(0.24,0.9,snow)),world);
}

fn precipitation_alpha(v: PrecipVertex) -> f32 {
    return weather_shelter_exposure(v.world,1u).x * v.color.a * (1.0-smoothstep(0.3,1.0,dot(v.uv,v.uv)));
}
@fragment fn fs_precipitation(v: PrecipVertex) -> @location(0) vec4<f32> {
    return vec4<f32>(v.color.rgb,precipitation_alpha(v));
}
@fragment fn fs_precipitation_coverage(v: PrecipVertex) -> @location(0) f32 {
    if precipitation_alpha(v)<=1.0/255.0 {discard;}
    return 1.0;
}
