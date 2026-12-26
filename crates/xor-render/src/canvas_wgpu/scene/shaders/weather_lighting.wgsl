// 无作者HDR源的动态天空使用同一半球辐亮度。GGX低频反射与Lambert分配同一份能量，
// 光滑湿面也能看到云天。带真实HDR源的路径继续由预过滤Cube与DFG负责。
// 各片元初始为零；玻璃族按厚度材质的实际采样改写，天空漫射与原背景透射共用一份能量。
var<private> glass_diffuse_transmission:f32;
fn weather_reflected_radiance(reflected:vec3<f32>,roughness:f32)->vec3<f32> {
    let width=max(0.025,roughness*roughness);
    var sky=sky_upper_radiance(mix(max(reflected.y,0.0),2.0/3.0,roughness*roughness));
    // 仅近镜面湿表面沿反射向量查询云层，粗糙面沿用半球均值。地平线附近连续淡出。
    let polished=(1.0-smoothstep(0.08,0.19,roughness))*smoothstep(0.01,0.12,reflected.y);
    if polished>0.0 && weather_wetness>0.0 && weather_sky_visibility>0.0 {
        let ray=normalize(reflected);
        // 云层投影从当前水膜出发，平移镜头时不把镜头位移又叠加到交点。
        let h=scene.cloud_layer.x+0.42*scene.cloud_layer.y-weather_receiver.y;
        let point=weather_receiver+ray*clamp(h/ray.y,0.0,50000.0);
        let cloud=weather_cloud_density(point);
        let radiance=mix(sky_celestial(ray),sky_cloud_radiance(),1.0-exp(-3.0*cloud));
        sky=mix(sky,radiance,polished*weather_wetness);
    }
    // 下半球反照取地面收到的半球均值，与云底回弹和漫反射使用同一环境。
    let ground=sky_upper_radiance(2.0/3.0)*ground_albedo_at(ground_exposure);
    return mix(ground,sky,smoothstep(-width,width,reflected.y))*weather_sky_visibility;
}
// 仅衰减天气提供的间接光。局部探针、作者 HDR 和局部灯各自保留原辐亮度。
fn weather_diffuse_radiance(normal:vec3<f32>)->vec3<f32> {
    let fallback=sky_ambient_at(normal,ground_exposure)*weather_sky_visibility;
    if weather_sky_visibility<=0.0 {return fallback;}
    let probe=weather_transfer(weather_receiver);
    if probe.coverage<=0.0 {return fallback;}
    let up=clamp(0.5+normal.y*0.5,0.0,1.0);
    // 同一树冠可能也有作者遮蔽体。较强的遮蔽生效，不再对实测天空重复乘暗。
    let sky=min(probe.value.a,weather_sky_visibility);
    let extra=min(1.0,weather_sky_visibility/max(probe.value.a,0.0001));
    // RGB 存整球均值，开阔地面的回弹集中于下半球，向上仅分配非天空部分。
    // 只叠加天气造成的反照率变化，湿地和积雪继续接收当前受光点的降水。
    let base_ground=ground_albedo_at(0.0);
    let now=ground_albedo_at(ground_exposure);
    let bounce=2.0*probe.value.rgb*min(vec3<f32>(1.0),now/base_ground)
        +probe.value.a*max(vec3<f32>(0.0),now-base_ground);
    let indirect=mix(min(bounce,vec3<f32>(1.0)),probe.value.rgb*(1.0-probe.value.a),up)*extra;
    var local=sky_upper_radiance(2.0/3.0)*(vec3<f32>(up*sky)+indirect);
    if probe.solar>0.0 {
        // 首碰处的静态遮挡已逐方向追踪，不能再乘受光点的直射阴影。
        // 方向灯已含大气透射。旧版取平均云消光，新版在光段中点查询同一风相位的密度。
        let tau=CLOUD_EXTINCTION_PER_M*scene.cloud_layer.y*scene.cloud_layer.w*0.55/max(scene.sky_sun.y,0.12);
        var beam=1.0-scene.sky_sun.w*scene.cloud_layer.z*(1.0-exp(-tau));
        if probe.octants && scene.sky_sun.w*scene.cloud_layer.z*scene.cloud_layer.w>0.0 && scene.sky_sun.y>0.015 {
            let lo=max(0.0,(scene.cloud_layer.x-weather_receiver.y)/scene.sky_sun.y);
            let hi=min(50000.0,(scene.cloud_layer.x+scene.cloud_layer.y-weather_receiver.y)/scene.sky_sun.y);
            beam=1.0;
            if hi>lo {
                let density=weather_cloud_density(weather_receiver+scene.sky_sun.xyz*((lo+hi)*0.5));
                beam=mix(1.0,exp(-density*(hi-lo)*CLOUD_EXTINCTION_PER_M),scene.sky_sun.w);
            }
        }
        let tint=probe.value.rgb/max(0.0001,max(probe.value.r,max(probe.value.g,probe.value.b)));
        let projected=mix(2.0,1.0-probe.value.a,up);
        let transfer=min(vec3<f32>(1.0),probe.solar*projected*tint);
        local+=scene.directional_radiance.xyz*(beam*extra/PI)*transfer;
    }
    return mix(fallback,local,probe.coverage);
}
fn weather_indirect_lighting(base:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,metallic:f32,
    roughness:f32,occlusion:f32,optics:SpecularSurface)->vec3<f32> {
    if occlusion==0.0 {return vec3<f32>(0.0);}
    let reflectance=physical_reflectance(base);
    let f0=mix(select(vec3<f32>(0.04),optics.f0,optics.enabled),reflectance,metallic);
    let f90=mix(select(vec3<f32>(1.0),optics.f90,optics.enabled),vec3<f32>(1.0),metallic);
    let nv=clamp(dot(normal,view),0.0,1.0);
    let fresnel=f0+(max(f0,f90*(1.0-roughness))-f0)*pow(1.0-nv,5.0);
    let reflection=weather_reflected_radiance(reflect(-view,normal),roughness);
    // 镜面仍看天空。漫反射系数全零时不访问三维传递场和云层光段，其他表面保留全部采样。
    let diffuse_weight=reflectance*(1.0-metallic)*(vec3<f32>(1.0)-fresnel);
    var diffuse=vec3<f32>(0.0);
    if any(diffuse_weight!=vec3<f32>(0.0)) && glass_diffuse_transmission!=1.0 {
        diffuse=diffuse_weight*weather_diffuse_radiance(normal);
    }
    return (diffuse*(1.0-glass_diffuse_transmission)+fresnel*reflection)*occlusion;
}
