// 每个字按 R0 B0 R1 B1 存一条 X 边，含第 31 到第 0 列。CPU 保留原始图集。
@group(0) @binding(8) var<storage,read> weather_voxels:array<u32>;

// 只做无损通道重排。继续用原 f32 归一化和 X、Y、Z 顺序，不引入定点滤波误差。
fn weather_pair(index:u32, weight:f32)->vec2<f32> {
    let word=weather_voxels[index];
    let lanes=vec4<u32>(word)>>vec4<u32>(0u,8u,16u,24u);
    let rb=vec4<f32>(lanes & vec4<u32>(255u))*(1.0/255.0);
    return mix(rb.xy,rb.zw,weight);
}
fn weather_formation_rb(uvw:vec3<f32>)->vec2<f32>{
    let address=fract(uvw)*32.0-0.5;
    let c=vec3<u32>(vec3<i32>(floor(address))) & vec3<u32>(31u);
    let f=fract(address);
    let next=(c.yz+vec2<u32>(1u)) & vec2<u32>(31u);
    let row=vec2<u32>(c.y,next.x)*32u+vec2<u32>(c.x);
    let slice=vec2<u32>(c.z,next.y)*1024u;
    let a=mix(weather_pair(slice.x+row.x,f.x),weather_pair(slice.x+row.y,f.x),f.y);
    let b=mix(weather_pair(slice.y+row.x,f.x),weather_pair(slice.y+row.y,f.x),f.y);
    return mix(a,b,f.z);
}
// R控制主体，B分别控制低垂云底和细节侵蚀。独立体采样只依赖Scene和图册，风场扰动由调用方传入。
fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {
    var density=0.0;
    if height>0.0 && height<1.0 {
        // 水平每体素600 m，垂向约3个主体与6个细节体素，避免薄云在高度方向被切成碎片。
        let uvw=vec3<f32>(horizontal*0.125,height*0.09375);
        let shape=weather_formation_rb(uvw);
        let cloud_floor=0.27*(1.0-smoothstep(0.25,0.75,shape.y));
        let crown=0.54+0.44*smoothstep(0.20,0.70,shape.x);
        let envelope=smoothstep(cloud_floor,cloud_floor+0.16,height)*(1.0-smoothstep(crown-0.28,crown,height));
        if envelope>0.0 {
            let detail=weather_formation_rb(uvw*vec3<f32>(4.0,4.0,2.0))-vec2<f32>(0.5);
            let body=shape.x+0.62*detail.x+0.34*detail.y*(1.0-envelope);
            // 中等覆盖的主体分界落在归一化信号中部，避免中性体素在半云量时完全消失。
            // 低覆盖保留晴空，极厚云层仍保留低密度孔洞。固定体素下随云量单调增加。
            let coverage=scene.cloud_layer.z;
            let edge=mix(0.76,0.28,coverage)-0.12*coverage*(1.0-coverage);
            let fill=smoothstep(edge-0.095,edge+0.15,body);
            // 饱和覆盖时仍保留局部密度差，避免阴天云底成为一张均匀的平面。
            density=fill*envelope*scene.cloud_layer.w*mix(0.56,1.0,smoothstep(0.12,0.72,body));
        }
    }
    return density;
}
