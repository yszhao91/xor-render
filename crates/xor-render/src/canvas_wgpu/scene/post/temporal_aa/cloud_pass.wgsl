// 仅透视单视图。半宽高视口从候选附件左上角开始，UV 的 Y 方向与纹理相反。
@fragment
fn fs_cloud_trace(input:SkyOutput)->@location(0) vec4<f32> {
    let pixel=vec2<i32>(input.position.xy)-sun_grid_offset();
    if pixel.x>=0 && (scene.light_counts.w&64u)!=0u {
        return sun_grid_entry(pixel);
    }
    let cloud=weather_cloud_transport(scene.camera_position.xyz,sky_world_direction(input));
    return vec4<f32>(encode_hdr(cloud.rgb),cloud.a);
}

@group(1) @binding(0) var cloud_trace: texture_2d<f32>;
@group(1) @binding(1) var cloud_filter: sampler;

@fragment
fn fs_cloud_composite(input:SkyOutput)->@location(0) vec4<f32> {
    let ray=sky_world_direction(input);
    moon_gradients(ray);
    let extent=ceil(scene.viewport_rect.zw*0.5);
    let uv=vec2<f32>(input.uv.x,1.0-input.uv.y);
    // 夹到半像素中心，奇数尺寸和小于宿主的视口也不读无效区。
    let pixel=clamp(uv*extent,vec2<f32>(0.5),extent-0.5);
    let cloud=textureSampleLevel(cloud_trace,cloud_filter,pixel/vec2<f32>(textureDimensions(cloud_trace)),0.0);
    let transport=vec4<f32>(cloud.rgb/HDR_STORAGE_SCALE,cloud.a);
    let color=weather_sky_finish(scene.camera_position.xyz,ray,transport);
    return vec4<f32>(encode_hdr(color),1.0);
}
