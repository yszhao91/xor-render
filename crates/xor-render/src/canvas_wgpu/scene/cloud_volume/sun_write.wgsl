// 同一云通道的第二个视口。直射仍积分四个样本，漫反射的太阳回弹保留原中点规则。
// 两者各自按真实方向投影，低太阳高度与截断光段不会从这里读。
fn sun_grid_entry(pixel:vec2<i32>)->vec4<f32> {
    let direction=-scene.directional_direction.xyz;
    let base=scene.cloud_layer.x;
    var result=vec2<f32>(1.0);
    if direction.y>0.0 {
        let light=normalize(direction);
        if light.y>0.015 {
            let q=(sun_grid_origin(light)+vec2<f32>(pixel))*0.25;
            result.x=cloud_shadow_visibility(vec3<f32>(q.x,base,q.y),light);
        }
    }
    let sun=scene.sky_sun.xyz;
    if sun.y>0.015 {
        let q=(sun_grid_origin(sun)+vec2<f32>(pixel))*0.25;
        result.y=sun_beam_midpoint(vec3<f32>(q.x,base,q.y),sun,0.0,min(50000.0,scene.cloud_layer.y/sun.y));
    }
    // 用空余的两个半精度分量保留每个结果的舍入残差。
    let high=unpack2x16float(pack2x16float(result));
    return vec4<f32>(high,(result-high)*2048.0);
}
