// 无资源绑定的TerrainWeights语义；主参数仍来自原编译常量节点。
fn ag_terrain_hash(value:u32)->u32 {
    let state=value*AG_HASH_MUL+AG_HASH_ADD;
    let word=((state>>((state>>28u)+4u))^state)*AG_HASH_WORD;
    return (word>>22u)^word;
}
fn ag_terrain_corner(cell:vec2<i32>)->f32 {
    let bits=bitcast<vec2<u32>>(cell);
    return f32(ag_terrain_hash(bits.x+ag_terrain_hash(bits.y))>>8u)*(1.0/16777216.0);
}
fn ag_noise(p:vec2<f32>)->f32 {
    let cell=vec2<i32>(floor(p));let f=fract(p);let u=f*f*(3.0-2.0*f);
    return mix(mix(ag_terrain_corner(cell),ag_terrain_corner(cell+vec2<i32>(1,0)),u.x),
        mix(ag_terrain_corner(cell+vec2<i32>(0,1)),ag_terrain_corner(cell+vec2<i32>(1)),u.x),u.y);
}
fn ag_terrain_weights(p:vec3<f32>,normal:vec3<f32>,slope:vec2<f32>,height:vec2<f32>,macro_scale:f32)->vec3<f32> {
    let rock=max(smoothstep(slope.x,slope.y,1.0-abs(normalize(normal).y)),smoothstep(height.x,height.y,p.y));
    let soil=smoothstep(AG_SOIL_LO,AG_SOIL_HI,AG_NOISE_COARSE*ag_noise(p.xz/macro_scale)+AG_NOISE_DETAIL*ag_noise(p.xz/(macro_scale*AG_DETAIL_SCALE)+vec2<f32>(AG_DETAIL_OFFSET)));
    return vec3<f32>((1.0-rock)*(1.0-soil),(1.0-rock)*soil,rock);
}
