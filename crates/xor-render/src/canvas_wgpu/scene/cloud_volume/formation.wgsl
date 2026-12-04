// 源图册按Z切片8列4行紧排，保持原mip0四通道，三个轴均在体素边界回绕。
@group(0) @binding(8) var<storage,read> weather_voxels:array<u32>;

fn weather_voxel(ijk:vec3<i32>)->vec2<f32>{
    let c=vec3<u32>(ijk)&vec3<u32>(31u);
    let w=weather_voxels[c.x+32u*(c.z&7u)+256u*(c.y+32u*(c.z>>3u))];
    return vec2<f32>(f32(w&255u),f32((w>>16u)&255u))*(1.0/255.0);
}
// 体素中心与GPU Repeat+Linear的规范化采样一致。G/A仍完整保存在只读银行中。
fn weather_formation_rb(uvw:vec3<f32>)->vec2<f32>{
    let address=fract(uvw)*32.0-0.5;
    let c=vec3<i32>(floor(address));
    let f=fract(address);
    let x=vec3<i32>(1,0,0);let y=vec3<i32>(0,1,0);let z=vec3<i32>(0,0,1);
    let a=mix(mix(weather_voxel(c),weather_voxel(c+x),f.x),mix(weather_voxel(c+y),weather_voxel(c+y+x),f.x),f.y);
    let b=mix(mix(weather_voxel(c+z),weather_voxel(c+z+x),f.x),mix(weather_voxel(c+z+y),weather_voxel(c+z+y+x),f.x),f.y);
    return mix(a,b,f.z);
}
// R决定团块，B改变局部云底，细部再读倍频R。米制云层包络、覆盖率与消光仍由Xor天气作者控制。
fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {
    var density=0.0;
    if height>0.0 && height<1.0 {
        let uvw=vec3<f32>(horizontal.x,horizontal.y,height)*vec3<f32>(0.125,0.125,0.20);
        let shape=weather_formation_rb(uvw);
        let cloud_floor=0.18*(1.0-shape.y);
        let envelope=smoothstep(cloud_floor,cloud_floor+0.18,height)*(1.0-smoothstep(0.60,1.0,height));
        if envelope>0.0 {
            let detail=weather_formation_rb(uvw*2.0).x-0.55;
            let shape_value=shape.x+0.6*detail;
            let threshold=mix(0.92,0.14,scene.cloud_layer.z);
            density=smoothstep(threshold,threshold+0.18,shape_value)*envelope*scene.cloud_layer.w;
        }
    }
    return density;
}
