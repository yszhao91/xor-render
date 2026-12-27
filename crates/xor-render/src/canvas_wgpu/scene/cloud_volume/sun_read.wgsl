// 复用 CloudTrace 左上方天空旁边的独立子矩形。候选在本次主图完成后才被时域输出覆盖。
@group(2) @binding(15) var sun_grid: texture_2d<f32>;
// XOR_SUN_SHARED
fn sun_grid_value(p:vec2<i32>,lane:u32)->f32 {
    let v=textureLoad(sun_grid,p,0);
    return v[lane]+v[lane+2u]*(1.0/2048.0);
}
fn sun_grid_lookup(p:vec3<f32>,light:vec3<f32>,lane:u32)->f32 {
    if (scene.light_counts.w&64u)==0u || light.y<=0.015 || p.y>scene.cloud_layer.x {return -1.0;}
    let base=scene.cloud_layer.x-p.y;
    if base+scene.cloud_layer.y>=50000.0*light.y {return -1.0;}
    let q=p.xz+light.xz*(base/light.y);
    // f32 世界位置的量化阶跃过大时回原积分。
    if any(abs(q)>vec2<f32>(65536.0)){return -1.0;}
    let uv=q*4.0-sun_grid_origin(light);
    if any(uv<vec2<f32>(0.0)) || any(uv>=vec2<f32>(255.0)){return -1.0;}
    let at=sun_grid_offset()+vec2<i32>(uv);
    let a=sun_grid_value(at,lane);
    let b=sun_grid_value(at+vec2<i32>(1,0),lane);
    let c=sun_grid_value(at+vec2<i32>(0,1),lane);
    let d=sun_grid_value(at+vec2<i32>(1,1),lane);
    // 急变区域走原积分，禁止在云隙/细薄云底跨边混合。
    if max(max(a,b),max(c,d))-min(min(a,b),min(c,d))>0.015625 {return -1.0;}
    let f=fract(uv);
    return clamp(mix(mix(a,b,f.x),mix(c,d,f.x),f.y),0.0,1.0);
}
fn sun_grid_direct(p:vec3<f32>,light:vec3<f32>)->f32 {
    let value=sun_grid_lookup(p,light,0u);
    if value>=0.0 {return value;}
    return cloud_shadow_visibility(p,light);
}
fn sun_grid_bounce(p:vec3<f32>,light:vec3<f32>,lo:f32,hi:f32)->f32 {
    let value=sun_grid_lookup(p,light,1u);
    if value>=0.0 {return value;}
    return sun_beam_midpoint(p,light,lo,hi);
}
