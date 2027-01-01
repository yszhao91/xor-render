// 历史是上一提交的完整云光程，不含天空、雨幕、月面、地物或闪电。
@group(1) @binding(2) var<uniform> cloud_view:TemporalAaView;

fn cloud_history_sample(ray:vec3<f32>,pixel:vec2<f32>)->vec4<f32> {
    let reject=vec4<f32>(0.0,0.0,0.0,-1.0);
    if cloud_view.flags.w!=2u || cloud_view.previous_host.w!=1.0 || abs(ray.y)<0.00001 {return reject;}
    let t=(cloud_view.current_host.w-cloud_view.current_host.y)/ray.y;
    if t<=0.0 || t>=50000.0 {return reject;}
    let world=cloud_view.current_host.xyz+ray*t+cloud_view.previous_host.xyz;
    let prev=cloud_view.previous_raster_view_projection*vec4<f32>(world,1.0);
    if !(prev.w>0.0) {return reject;}
    let extent=ceil(cloud_view.previous_rect.zw*0.5);
    let p=(prev.xy/prev.w*vec2<f32>(0.5,-0.5)+0.5)*extent;
    // 限制运动幅度及双线性足迹。禁止跨入右侧云影格或无效矩形。
    if !all(p>=vec2<f32>(0.5)) || !all(p<extent-0.5) || any(abs(p-pixel)>vec2<f32>(1.5)) {
        return reject;
    }
    let uv=p/vec2<f32>(textureDimensions(cloud_trace));
    let a=textureGather(3,cloud_trace,cloud_filter,uv);
    // 云隙、边缘和薄云不跨透射率台阶混色。原位重新积分。
    if max(max(a.x,a.y),max(a.z,a.w))-min(min(a.x,a.y),min(a.z,a.w))>0.015625 {return reject;}
    return textureSampleLevel(cloud_trace,cloud_filter,uv,0.0);
}
