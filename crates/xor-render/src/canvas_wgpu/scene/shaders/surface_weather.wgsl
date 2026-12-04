// 仅场景中受照的不透明/裁切表面（含叶片）承接天气。主图与导出表面使用同一组权重。
fn weather_deposition(world:vec3<f32>,normal:vec3<f32>,unlit:f32,alpha_mode:f32,interaction:u32)->vec3<f32> {
    var amounts=vec3<f32>(scene.weather_surface.zw,scene.weather_light.z);
    var result=vec3<f32>(0.0);
    if any(amounts!=vec3<f32>(0.0)) && unlit<=0.5 && alpha_mode != -2.0 && (interaction&4u)==0u {
        amounts *= weather_shelter_exposure(world);
        let up = normal.y;
        let wet = amounts.x * (0.3+0.7*smoothstep(-0.2,0.55,up));
        let snow = amounts.y * smoothstep(0.32,0.85,up);
        let dust = amounts.z * smoothstep(0.18,0.83,up) * (1.0-wet);
        result=vec3<f32>(wet,snow,dust);
    }
    return result;
}
fn weather_albedo(base:vec3<f32>,deposition:vec3<f32>)->vec3<f32> {
    let damp = base * (1.0-0.32*deposition.x);
    // 保留表面纹理差异，尘土在湿润及覆雪时让位给水膜与雪层。
    let dusty = mix(damp,vec3<f32>(0.43,0.28,0.14),deposition.z*0.78);
    let grain = dot(base,vec3<f32>(0.2126,0.7152,0.0722));
    return mix(dusty,vec3<f32>(0.82,0.86,0.91)*(0.85+0.15*grain),deposition.y);
}
fn weather_roughness(dry:f32,deposition:vec3<f32>)->f32 {
    let film = min(dry,0.09+0.23*dry);
    let wet = mix(dry,film,deposition.x);
    return mix(mix(wet,0.91,deposition.z),0.84,deposition.y);
}
