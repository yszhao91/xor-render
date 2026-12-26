// 源图册按Z切片8列4行紧排，保持原mip0四通道，三个轴均在体素边界回绕。
@group(0) @binding(8) var<storage,read> weather_voxels:array<u32>;

// 将同一体素行的相邻 X 地址配成一对。32³ 八列切片图册仍是原始 RGBA8，
// X 与 Y 的回绕不能向相邻切片进位，Z 的第 7→8 层和第 31→0 层独立跨行。
fn weather_pair(row:u32, x:vec2<u32>, weight:f32)->vec2<f32> {
    let pair=vec2<u32>(weather_voxels[row+x.x],weather_voxels[row+x.y]);
    let red=vec2<f32>(pair & vec2<u32>(255u))*(1.0/255.0);
    let blue=vec2<f32>((pair>>vec2<u32>(16u)) & vec2<u32>(255u))*(1.0/255.0);
    return mix(vec2<f32>(red.x,blue.x),vec2<f32>(red.y,blue.y),weight);
}
// 先按轴生成两个独立周期坐标，再复用四个行首，仍按 X、Y、Z 顺序浮点插值。
fn weather_formation_rb(uvw:vec3<f32>)->vec2<f32>{
    let address=fract(uvw)*32.0-0.5;
    let c=vec3<u32>(vec3<i32>(floor(address))) & vec3<u32>(31u);
    let d=(c+vec3<u32>(1u)) & vec3<u32>(31u);
    let f=fract(address);
    let x=vec2<u32>(c.x,d.x);
    let row=vec2<u32>(c.y,d.y)*256u;
    let z=vec2<u32>(c.z,d.z);
    let slice=(z & vec2<u32>(7u))*32u+(z>>vec2<u32>(3u))*8192u;
    let a=mix(weather_pair(slice.x+row.x,x,f.x),weather_pair(slice.x+row.y,x,f.x),f.y);
    let b=mix(weather_pair(slice.y+row.x,x,f.x),weather_pair(slice.y+row.y,x,f.x),f.y);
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
