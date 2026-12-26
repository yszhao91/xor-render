// 水平周期256个2400米格。整数hash不依赖sin或大世界f32坐标的低位。
fn weather_hash(cell:vec3<i32>)->f32 {
    let c=vec3<u32>(cell) & vec3<u32>(255u);
    var h=(c.x*1597334677u) ^ (c.y*3812015801u) ^ (c.z*2798796415u);
    h=(h ^ (h >> 16u))*2246822519u;
    return f32((h ^ (h >> 13u)) >> 8u) * (1.0/16777216.0);
}
// 每轴只算低、高两个哈希乘积，复用到八个格点。按无符号位模式回绕，
// 负坐标及跨周期的端点与 weather_hash 完全一致，插值仍按 X、Y、Z 次序。
fn cloud_corners(x:vec2<u32>,y:vec2<u32>,z:u32)->vec4<f32> {
    var h=x.xyxy ^ y.xxyy ^ vec4<u32>(z);
    h=(h ^ (h >> vec4<u32>(16u)))*2246822519u;
    return vec4<f32>((h ^ (h >> vec4<u32>(13u))) >> vec4<u32>(8u))*(1.0/16777216.0);
}
fn cloud_plane(v:vec4<f32>,u:vec2<f32>)->f32 {
    return mix(mix(v.x,v.y,u.x),mix(v.z,v.w,u.x),u.y);
}
struct CloudCell { low:vec4<f32>, high:vec4<f32> }
fn cloud_cell(p:vec3<f32>)->CloudCell {
    let c=vec3<u32>(vec3<i32>(floor(p))) & vec3<u32>(255u);
    let d=(c+vec3<u32>(1u)) & vec3<u32>(255u);
    let x=vec2<u32>(c.x,d.x)*1597334677u;
    let y=vec2<u32>(c.y,d.y)*3812015801u;
    let z=vec2<u32>(c.z,d.z)*2798796415u;
    return CloudCell(cloud_corners(x,y,z.x),cloud_corners(x,y,z.y));
}
fn cloud_in_cell(cell:CloudCell,p:vec3<f32>)->f32 {
    let f=fract(p); let u=f*f*(vec3<f32>(3.0)-2.0*f);
    return mix(cloud_plane(cell.low,u.xy),cloud_plane(cell.high,u.xy),u.z);
}
fn cloud_noise(p:vec3<f32>)->f32 {
    return cloud_in_cell(cloud_cell(p),p);
}
// 地面蓄水只查询 Y=0 截面。沿 X、Z 插值时，另一层的四角权重恒为零。
fn ground_noise(xz:vec2<f32>)->f32 {
    let c=vec2<u32>(vec2<i32>(floor(xz))) & vec2<u32>(255u);
    let d=(c+vec2<u32>(1u)) & vec2<u32>(255u);
    let f=fract(xz);
    return cloud_plane(cloud_corners(vec2<u32>(c.x,d.x)*1597334677u,
        vec2<u32>(c.y,d.y)*2798796415u,0u),f*f*(vec2<f32>(3.0)-2.0*f));
}
// 米制体消光系数，背景积分、云内自遮蔽和落在地物上的云影共用。
const CLOUD_EXTINCTION_PER_M:f32=0.003;
// 低限设备及无来源的程序天气保持同一原密度函数。正式源装配只替换该采样入口。
fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {return -1.0;}
// 体密度为无量纲，云层基高/厚度/消光长度均用米。云影与背景共用同一密度定义。
fn weather_cloud_density(point:vec3<f32>)->f32 {
    let height=(point.y-scene.cloud_layer.x)/scene.cloud_layer.y;
    if height<=0.0 || height>=1.0 {return 0.0;}
    // 在大世界米坐标转换到格坐标前包裹，保证着色器转i32的定义域。
    let cell=(point.xz+scene.cloud_wind.zw)*(1.0/2400.0);
    let horizontal=cell-round(cell*(1.0/256.0))*256.0;
    var density=0.0;
    if (scene.light_counts.w & 16u)!=0u {
        // 150 m与37.5 m两档扰动跟随同一风相位，整数倍频保证水平回绕。
        let p=vec3<f32>(horizontal.x,height*scene.cloud_layer.y/2400.0,horizontal.y);
        let billow=cloud_noise(p*16.0+vec3<f32>(21.0,37.0,11.0))-0.5;
        let ripple=cloud_noise(p*64.0+billow*0.8)-0.5;
        let warp=0.20*billow+0.07*ripple;
        // 收缩端点的垂直偏移，保持云底与云顶处密度严格为零。
        let h=height+warp*(4.0*height*(1.0-height));
        density=authored_cloud_density(horizontal+vec2<f32>(billow,ripple)*0.065,h);
        // 空体元后续只会乘有限遮罩，跳过不会改变积分点、权重或采样精度。
        if density==0.0 {return 0.0;}
        // 满覆盖时 mix(coverage²,1,t) 恒为一，源体密度、云底扰动与积分不变。
        if scene.cloud_layer.z==1.0 {return density;}
        // 覆盖度只给出区域平均值。480 m 量级的垂直气团形成连贯云隙，避免斜视时各高度噪声相互填满。
        let column=cloud_noise(vec3<f32>(horizontal*5.0,13.25))+0.33*billow+0.12*ripple;
        let edge=0.78-0.64*scene.cloud_layer.z;
        // 云隙只调制次级细节，不能覆盖体纹理给出的云底和主体。
        // 覆盖度越高，保留的光学厚度下限越高。源密度为零的地方仍然透光。
        let coverage=scene.cloud_layer.z;
        density*=mix(coverage*coverage,1.0,smoothstep(edge-0.10,edge+0.13,column));
    } else {
        let p=vec3<f32>(horizontal.x, height*1.25+13.0,horizontal.y);
        let detail=cloud_noise(p*2.0+vec3<f32>(17.0,9.0,29.0));
        let body=cloud_noise(p)*0.70+detail*0.30;
        let base=0.16*(1.0-detail);
        let envelope=smoothstep(base,base+0.18,height)*(1.0-smoothstep(0.60,1.0,height));
        let threshold=mix(0.92,0.14,scene.cloud_layer.z);
        density=smoothstep(threshold,threshold+0.18,body)*envelope*scene.cloud_layer.w;
    }
    return density;
}
// 原体纹B控制云底过渡，R控制主体。对实走光段做四等分中点积分，
// 正权和为1，晴天或无显式体的程序路径保留原开销。
fn cloud_shadow_visibility(point:vec3<f32>,light:vec3<f32>)->f32 {
    var visibility=1.0;
    if scene.sky_moon.w>0.0 && scene.sky_sun.w>0.0 && scene.cloud_layer.z*scene.cloud_layer.w>0.0 && light.y>0.015 {
        if max(dot(light,scene.sky_sun.xyz),dot(light,scene.sky_moon.xyz))>=0.995 {
            let bottom=max(0.0,(scene.cloud_layer.x-point.y)/light.y);
            let top=min(50000.0,(scene.cloud_layer.x+scene.cloud_layer.y-point.y)/light.y);
            if top>bottom {
                let authored=(scene.light_counts.w & 16u)!=0u;
                let count=select(1u,4u,authored);
                let step=select(1.0,0.25,authored);
                var density=0.0;
                // 循环界是逐视口一致值，共用一份体读取指令。覆盖下部/主体/上部光段。
                for(var i=0u;i<count;i+=1u){
                    let t=(f32(i)+0.5)*step;
                    density+=weather_cloud_density(point+light*mix(bottom,top,t));
                }
                density*=step;
                let transmittance=exp(-density*(top-bottom)*CLOUD_EXTINCTION_PER_M);
                visibility=mix(1.0,transmittance,scene.sky_sun.w);
            }
        }
    }
    return visibility;
}

fn sun_beam_midpoint(p:vec3<f32>,light:vec3<f32>,lo:f32,hi:f32)->f32 {
    let density=weather_cloud_density(p+light*((lo+hi)*0.5));
    return mix(1.0,exp(-density*(hi-lo)*CLOUD_EXTINCTION_PER_M),scene.sky_sun.w);
}
