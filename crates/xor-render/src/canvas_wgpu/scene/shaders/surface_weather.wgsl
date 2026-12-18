// 仅场景中受照的不透明/裁切表面（含叶片）承接天气。主图与导出表面使用同一组权重。
fn weather_deposition(world:vec3<f32>,normal:vec3<f32>,unlit:f32,alpha_mode:f32,interaction:u32)->vec3<f32> {
    var amounts=vec3<f32>(scene.weather_surface.zw,scene.weather_light.z);
    var result=vec3<f32>(0.0);
    if any(amounts!=vec3<f32>(0.0)) && unlit<=0.5 && alpha_mode != -2.0 && (interaction&4u)==0u {
        amounts *= weather_shelter_exposure(world);
        let up = normal.y;
        var wet = amounts.x * (0.3+0.7*smoothstep(-0.2,0.55,up));
        // 同一湿度下保留湿斑变化，避免把所有地物统一刷成镜面。
        if wet>0.0 {
            let moisture_field=cloud_noise(world*0.72)*0.72+cloud_noise(world*3.0)*0.28;
            wet*=mix(0.36,1.0,smoothstep(0.28,0.66,moisture_field));
        }
        let snow = amounts.y * smoothstep(0.32,0.85,up);
        let dust = amounts.z * smoothstep(0.18,0.83,up) * (1.0-wet);
        result=vec3<f32>(wet,snow,dust);
    }
    return result;
}
fn weather_albedo(base:vec3<f32>,deposition:vec3<f32>)->vec3<f32> {
    let damp = base * (1.0-0.50*deposition.x);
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

// 近地雨滴在潮湿的朝上表面形成短暂环纹。0.5 m 单元中的波前半径不超过 0.14 m。
// 直接扰动受光法线，场景与导出共用；足迹过大时淡出以抑制远距离闪烁。
fn weather_ripple(world:vec3<f32>, n:vec3<f32>, wet:f32, dx:vec3<f32>, dy:vec3<f32>)->vec3<f32> {
    let intensity=scene.weather_surface.x*wet*smoothstep(0.78,0.97,n.y);
    if intensity<=0.0 {return n;}
    let footprint=max(length(dx),length(dy));
    if footprint>=0.065 {return n;}
    let grid=world.xz*2.0;
    let key=vec3<i32>(vec2<i32>(floor(grid)),7);
    let age=fract(scene.shader_frame.x*1.9+weather_hash(key));
    let offset=vec2<f32>(weather_hash(key.yzx),weather_hash(key.zxy))-0.5;
    let delta=(fract(grid)-0.5-0.3*offset)*0.5;
    let r=length(delta);
    let phase=(r-0.14*age)/max(0.012,footprint);
    let wave=phase*exp(-phase*phase)*sin(3.14159*age)*(1.0-age);
    let slope=delta/max(0.001,r)*wave*intensity*(1.0-smoothstep(0.01,0.065,footprint));
    return normalize(n+vec3<f32>(slope.x,0.0,slope.y));
}
