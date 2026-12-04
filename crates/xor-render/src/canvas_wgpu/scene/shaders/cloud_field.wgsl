// 水平周期256个2400米格。整数hash不依赖sin或大世界f32坐标的低位。
fn weather_hash(cell:vec3<i32>)->f32 {
    let c=vec3<u32>(cell) & vec3<u32>(255u);
    var h=(c.x*1597334677u) ^ (c.y*3812015801u) ^ (c.z*2798796415u);
    h=(h ^ (h >> 16u))*2246822519u;
    return f32((h ^ (h >> 13u)) >> 8u) * (1.0/16777216.0);
}
fn cloud_noise(p:vec3<f32>)->f32 {
    let k=vec3<i32>(floor(p)); let f=fract(p); let u=f*f*(vec3<f32>(3.0)-2.0*f);
    let x00=mix(weather_hash(k),weather_hash(k+vec3<i32>(1,0,0)),u.x);
    let x10=mix(weather_hash(k+vec3<i32>(0,1,0)),weather_hash(k+vec3<i32>(1,1,0)),u.x);
    let x01=mix(weather_hash(k+vec3<i32>(0,0,1)),weather_hash(k+vec3<i32>(1,0,1)),u.x);
    let x11=mix(weather_hash(k+vec3<i32>(0,1,1)),weather_hash(k+vec3<i32>(1,1,1)),u.x);
    return mix(mix(x00,x10,u.y),mix(x01,x11,u.y),u.z);
}
// 低限设备及无来源的程序天气保持同一原密度函数。正式源装配只替换该采样入口。
fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {return -1.0;}
// 体密度为无量纲，云层基高/厚度/消光长度均用米。云影与背景共用同一密度定义。
fn weather_cloud_density(point:vec3<f32>)->f32 {
    let height=(point.y-scene.cloud_layer.x)/scene.cloud_layer.y;
    let envelope=smoothstep(0.0,0.2,height)*(1.0-smoothstep(0.60,1.0,height));
    // 在大世界米坐标转换到格坐标前包裹，保证着色器转i32的定义域。
    let cell=(point.xz+scene.cloud_wind.zw)*(1.0/2400.0);
    let horizontal=cell-round(cell*(1.0/256.0))*256.0;
    var density=0.0;
    if (scene.light_counts.w & 16u)!=0u {
        density=authored_cloud_density(horizontal,height);
    } else {
        let p=vec3<f32>(horizontal.x, height*1.25+13.0,horizontal.y);
        let body=cloud_noise(p)*0.70+cloud_noise(p*2.0+vec3<f32>(17.0,9.0,29.0))*0.30;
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
                let transmittance=exp(-density*(top-bottom)*0.003);
                visibility=mix(1.0,transmittance,scene.sky_sun.w);
            }
        }
    }
    return visibility;
}
