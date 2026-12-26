// 米制近地大气的单散射近似：Rayleigh/Mie垂直光学深度乘倾斜气团质量，无新增纹理。
fn sky_airmass(elevation:f32)->f32 {
    let h=max(elevation,0.0);
    return 1.0/(h+0.025*exp(-15.0*h));
}
// 向天空与地表投射同一线性闪电辐亮度。
fn lightning_radiance()->vec3<f32> {return vec3<f32>(1.4,1.7,2.5)*scene.weather_light.x;}
fn sky_daylight()->f32 {return smoothstep(-0.11,0.09,scene.sky_sun.y);}
// 同一层的低频天空辐亮度供体散射、地表漫射和光滑表面反照共用。
fn sky_cloud_ambient()->vec3<f32> {
    return mix(vec3<f32>(0.0015,0.0025,0.005),vec3<f32>(0.21,0.25,0.33),sky_daylight());
}
// 半球均值的地面反射率估计。积雪提高反照率，积尘偏暖，裸地湿润后变暗。
fn ground_albedo_at(exposure:f32)->vec3<f32> {
    let soil=mix(vec3<f32>(0.16,0.13,0.10),vec3<f32>(0.30,0.19,0.095),scene.weather_light.z*exposure);
    return mix(soil*(1.0-0.42*scene.weather_surface.z*exposure),vec3<f32>(0.70,0.76,0.82),scene.weather_surface.w*exposure);
}
fn sky_ground_albedo()->vec3<f32> {
    return ground_albedo_at(1.0);
}
fn sky_rain_tint()->vec3<f32> {
    return mix(vec3<f32>(1.0),vec3<f32>(0.35,0.42,0.53),scene.weather_surface.x);
}
fn sky_cloud_radiance()->vec3<f32> {
    return (sky_cloud_ambient()+0.55*scene.weather_light.w*scene.celestial.yzw)*sky_rain_tint();
}
fn sky_upper_radiance(up:f32)->vec3<f32> {
    let day=sky_daylight();
    let clear=mix(vec3<f32>(0.56,0.64,0.77),vec3<f32>(0.14,0.29,0.49),sqrt(clamp(up,0.0,1.0)));
    let clear_sky=mix(vec3<f32>(0.0012,0.0025,0.0065),clear*mix(vec3<f32>(1.0),scene.celestial.yzw,0.35),day);
    // 与宿主云漫射使用相同的平均填充率0.55。掠射光程有上限，避免地平线数值发散。
    let opacity=1.0-exp(-CLOUD_EXTINCTION_PER_M*scene.cloud_layer.y*scene.cloud_layer.w*0.55/max(up,0.12));
    return mix(clear_sky,sky_cloud_radiance(),scene.cloud_layer.z*opacity);
}
fn sky_ambient(normal:vec3<f32>)->vec3<f32> {
    return sky_ambient_at(normal,1.0);
}
fn sky_ambient_at(normal:vec3<f32>,exposure:f32)->vec3<f32> {
    // 漫射半球中∫cos²/∫cos=2/3，地平面以下用低反照率的地面回弹。
    let upper=sky_upper_radiance(2.0/3.0);
    let lower=upper*ground_albedo_at(exposure);
    return mix(lower,upper,clamp(normal.y*0.5+0.5,0.0,1.0));
}
// 星点按球面方向量化；日光及云体前向积分自然遮蔽。近地观察不要求星表资源。
fn sky_stars(d:vec3<f32>)->f32 {
    let p=d*250.0; let k=vec3<i32>(floor(p));
    let chance=weather_hash(k);
    let r=length(fract(p)-vec3<f32>(0.5));
    return smoothstep(0.91,1.0,chance)*(1.0-smoothstep(0.10,0.33,r))*0.65;
}
fn sky_celestial(d:vec3<f32>)->vec3<f32> {
    let sun=scene.sky_sun.xyz;
    let mu=clamp(dot(d,sun),-1.0,1.0);
    let day=sky_daylight();
    let air=vec3<f32>(0.0716,0.1332,0.29);
    var medium=air;
    if scene.weather_light.y>0.0 {
        // 从宿主同一太阳透射率还原垂直光学深度，避免两份沙尘系数。
        medium=-log(max(scene.celestial.yzw,vec3<f32>(1e-25)))/sky_airmass(sun.y);
    }
    let view_depth=medium*sky_airmass(d.y);
    let attenuation=vec3<f32>(1.0)-exp(-view_depth);
    let rayleigh=0.05968*(1.0+mu*mu);
    let mie=0.02689/pow(max(1.5776-1.52*mu,0.0576),1.5);
    let dust_scattering=max(medium-air,vec3<f32>(0.0))*vec3<f32>(0.95,0.75,0.50)*(0.7*mie+0.024);
    let scattered=(vec3<f32>(0.0464,0.108,0.2648)*rayleigh+vec3<f32>(0.0252*mie)+dust_scattering)
        /medium*attenuation*scene.celestial.yzw*12.0;
    // 清空的单散射模型缺少多次散射的漫射底光，使用同一半球均值近似回填；
    // 光学厚度已经包含沙尘，勿在高消光下重复加蓝色天空。
    // 云隙必须露出晴空。云层已由视线积分，不在背景漫射中重复覆盖。
    let clear=mix(vec3<f32>(0.55,0.69,0.85),vec3<f32>(0.08,0.24,0.54),sqrt(clamp(d.y,0.0,1.0)));
    let diffuse=clear*(1.0-smoothstep(0.0,0.75,scene.weather_light.y));
    let disk=(1.0-smoothstep(0.0042,0.0051,length(d-sun)))*26.0;
    var radiance=vec3<f32>(0.0012,0.0025,0.0065)+day*(scattered+0.36*diffuse+disk*scene.celestial.yzw);
    if d.y>0.0 {
        let moon=scene.sky_moon.xyz;
        let delta=d-moon; let radius=0.00452;
        let chord=length(delta)/radius;
        var star_visibility=1.0;
        if chord<1.05 {
            let tangent=(delta-dot(delta,moon)*moon)/radius;
            let face=normalize(tangent-moon*sqrt(max(0.0,1.0-dot(tangent,tangent))));
            // 日月张角确定亮弦的朝向，照亮面积由天文作者给出；满月/新月无切向分量。
            let east=sun-dot(moon,sun)*moon;
            let side=east*inverseSqrt(max(dot(east,east),1e-12));
            let cos_phase=2.0*scene.celestial.x-1.0;
            let to_sun=side*sqrt(max(0.0,1.0-cos_phase*cos_phase))-moon*cos_phase;
            let surface=moon_radiance(tangent,moon,face,to_sun,day);
            let mask=(1.0-smoothstep(0.90,1.05,chord))*surface.a;
            radiance+=surface.rgb*mask*exp(-view_depth);
            // 满月与新月同样遮挡更远的星；空气入射光依然位于观察者前景。
            star_visibility-=mask;
        }
        if day<1.0 {
            radiance+=(1.0-day)*star_visibility*vec3<f32>(sky_stars(d))*smoothstep(0.0,0.08,d.y);
        }
    }
    return mix(sky_ambient(vec3<f32>(0.0,-1.0,0.0))*0.3,radiance,smoothstep(-0.045,0.015,d.y));
}
// 地面、云内与云上相机使用同一有限厚度体。最多16步，选择4..16步由原帧Uniform冻结。
fn cloud_phase_hg(mu:f32,g:f32)->f32 {
    let den=1.0+g*g-2.0*g*mu;
    return (1.0-g*g)/(12.5663706*den*sqrt(den));
}
// 左端Gauss-Radau积分复用当前点。4至11步时只增加一次体查询，高质量档再补一次。
// 两组节点和权重定义在[0,1]，50 km截断时也不假设最远点就是云顶。
fn cloud_view_sample(point:vec3<f32>,sun_up:bool)->vec2<f32> {
    let sun=scene.sky_sun.xyz;
    let to_top=(scene.cloud_layer.x+scene.cloud_layer.y-point.y)/max(sun.y,1e-6);
    let length_m=clamp(to_top,0.0,50000.0);
    let high=scene.sky_moon.w>=12.0;
    let taps=select(2u,3u,high);
    let nodes=select(vec3<f32>(0.0,0.66666667,0.0),vec3<f32>(0.0,0.35505103,0.84494897),high);
    let weights=select(vec3<f32>(0.25,0.75,0.0),vec3<f32>(0.11111111,0.51248583,0.37640306),high);
    var local=0.0;var sum=0.0;
    // 主视线与光线保持一个取样调用点，避免FXC内联多份三线性采样。
    for(var tap=0u;tap<taps;tap+=1u) {
        let sampled=weather_cloud_density(point+sun*(nodes[tap]*length_m));
        if tap==0u {
            local=sampled;
            if local<=0.0 || !sun_up {break;}
        }
        sum+=weights[tap]*sampled;
    }
    return vec2<f32>(local,length_m*CLOUD_EXTINCTION_PER_M*sum);
}
// 双瓣HG保留小角前向亮边与背光散射。两级多重散射共享光程，逐级趋向各向同性。
fn sky_cloud_integral(eye:vec3<f32>,ray:vec3<f32>,start:f32,end:f32)->vec4<f32> {
    let count=u32(scene.sky_moon.w);let step=(end-start)/f32(count);
    let mu=clamp(dot(ray,scene.sky_sun.xyz),-1.0,1.0);
    let phase=mix(cloud_phase_hg(mu,-0.18),cloud_phase_hg(mu,0.57),0.76);
    let broad=cloud_phase_hg(mu,0.16);
    let sun_up=scene.sky_solar_illuminance>0.0 && scene.sky_sun.y>0.0;
    let beam=scene.sky_solar_illuminance*scene.celestial.yzw;
    let sky=sky_cloud_ambient();
    let bounce=sky_ground_albedo()*sky_upper_radiance(2.0/3.0);
    let extinction=CLOUD_EXTINCTION_PER_M*scene.cloud_layer.w*scene.cloud_layer.y;
    let tint=sky_rain_tint();
    var scatter=vec3<f32>(0.0);var transmittance=1.0;
    for(var i=0u;i<count;i++){
        let point=eye+ray*(start+(f32(i)+0.5)*step);
        let sample=cloud_view_sample(point,sun_up);
        let density=sample.x;
        if density>0.0 {
            let opacity=1.0-exp(-density*CLOUD_EXTINCTION_PER_M*step);
            let height=clamp((point.y-scene.cloud_layer.x)/scene.cloud_layer.y,0.0,1.0);
            // 双流近似的上下半球路径分开计算。太阳斜程只进入直射与多散射，避免夜晚失去云底层次。
            let column=1.7320508*extinction*(0.35+0.65*density/max(scene.cloud_layer.w,1e-6));
            let hemi=exp(-column*vec2<f32>(1.0-height,height));
            var source=sky*(0.16+0.52*hemi.x)+bounce*(0.32*hemi.y);
            if sun_up {
                let transmission=exp(-sample.y);
                let half_depth=sqrt(transmission);
                // 离开直射束的能量按0.50与0.24分配，近似有效光程分别减半与减至四分之一。
                // 高质量档把原第二阶的部分通量留给短光程各向同性散射。无额外体纹理读取。
                let quarter_depth=sqrt(half_depth);
                let diffuse_tail=select(quarter_depth,mix(quarter_depth,sqrt(quarter_depth),0.32),count>=12u);
                let multiple=(1.0-transmission)*(0.50*broad*half_depth+0.24*0.07957747*diffuse_tail);
                source+=beam*(phase*transmission+multiple);
            }
            scatter+=transmittance*opacity*source*tint;
            transmittance*=1.0-opacity;
            if transmittance<0.008 {break;}
        }
    }
    return vec4<f32>(scatter,transmittance);
}

// 雨幕只计算高度雾之外的局部水滴消光。4 个中点共享世界风位移，水平周期与云层一致。
// 在 160 m 内积分，离地越高消光越弱。近景四个中点落在同一格时共享八角散列。
fn rain_layer(p:vec3<f32>,sheet:f32)->f32 {
    let layer=exp(-max(p.y-scene.fog_density_height.z,0.0)/90.0);
    return layer*smoothstep(0.26,0.74,sheet);
}
fn rain_veil(background:vec3<f32>,eye:vec3<f32>,ray:vec3<f32>,distance_m:f32)->vec3<f32> {
    let rain=scene.weather_surface.x;
    if rain<=0.0 || scene.sky_moon.w<12.0 {return background;}
    let range_m=min(distance_m,160.0);
    let origin=eye+vec3<f32>(scene.cloud_wind.z,0.0,scene.cloud_wind.w);
    var column=0.0;
    let size=vec3<f32>(48.0,120.0,48.0);
    let a=(origin+ray*(range_m*0.125))/size;
    let b=(origin+ray*(range_m*0.875))/size;
    // 直线段在凸格子内。比较未回绕的整数坐标，跨格时逐点独立取值。
    if all(floor(a)==floor(b)) {
        let cell=cloud_cell(a);
        for(var i=0u;i<4u;i++) {
            let p=origin+ray*(range_m*(f32(i)+0.5)*0.25);
            column+=rain_layer(p,cloud_in_cell(cell,p/size));
        }
    } else {
        for(var i=0u;i<4u;i++) {
            let p=origin+ray*(range_m*(f32(i)+0.5)*0.25);
            column+=rain_layer(p,cloud_noise(p/size));
        }
    }
    // 满强度暴雨时低空连续水幕的平均消光长度约 77 m。小雨沿用原稀疏水滴。
    let extinction=mix(0.004,0.026,smoothstep(0.55,1.0,rain));
    let depth=range_m*0.25*column*rain*rain*extinction;
    let source=sky_cloud_radiance()+lightning_radiance();
    return mix(background,source,1.0-exp(-depth));
}

// 风卷起的近地雪尘。前景与天空共用同一段视线，按世界米坐标和积分风位移采样。
// 低于强风门限只保留原高度雾。强风下额外消光长度约 32 m（雪）或 24 m（尘）。
fn blowing_weather(background:vec3<f32>,eye:vec3<f32>,ray:vec3<f32>,distance_m:f32)->vec3<f32> {
    let snow=scene.weather_surface.y;
    let dust=scene.weather_light.y;
    let load=max(snow,dust);
    if load<=0.0 || scene.sky_moon.w<=0.0 {return background;}
    let wind=smoothstep(2.5,6.0,length(scene.cloud_wind.xy));
    if wind<=0.0 {return background;}
    let range_m=min(distance_m,160.0);
    // 水平格距 12 m 与 3 m 都可整除风场的 614400 m 循环，垂直方向压扁成片。
    let origin=eye+vec3<f32>(scene.cloud_wind.z,0.0,scene.cloud_wind.w);
    let base=scene.fog_density_height.z;
    var column=0.0;
    for(var i=0u;i<4u;i++){
        let p=origin+ray*(range_m*(f32(i)+0.5)*0.25);
        let height=max(p.y-base,0.0);
        let broad=cloud_noise(p/vec3<f32>(12.0,3.0,12.0));
        let ripple=cloud_noise(p/vec3<f32>(3.0,0.7,3.0));
        column+=exp(-height/42.0)*(0.24+1.5*smoothstep(0.22,0.78,0.74*broad+0.26*ripple));
    }
    let depth=range_m*0.25*column*wind*(snow*snow/32.0+dust*dust/24.0);
    let tint=mix(vec3<f32>(0.60,0.68,0.76),vec3<f32>(0.46,0.27,0.115),dust/(snow+dust));
    let source=tint*(0.008+sky_daylight()*(0.54+0.11*ray.y))+lightning_radiance();
    return mix(background,source,1.0-exp(-depth));
}

// RGB 保存沿视线积分的散射，A 保存无量纲透射率。天体在合成时仍逐像素求值。
fn weather_cloud_transport(eye:vec3<f32>,ray:vec3<f32>)->vec4<f32> {
    if scene.cloud_layer.z*scene.cloud_layer.w>0.0 {
        let bottom=scene.cloud_layer.x-eye.y;let top=bottom+scene.cloud_layer.y;
        var start=0.0;var end=50000.0;
        if abs(ray.y)<0.00001 {
            if bottom>0.0 || top<0.0 {end=0.0;}
        } else {
            let t0=bottom/ray.y;let t1=top/ray.y;
            start=max(0.0,min(t0,t1));end=min(end,max(t0,t1));
        }
        if end>start {return sky_cloud_integral(eye,ray,start,end);}
    }
    return vec4<f32>(0.0,0.0,0.0,1.0);
}

fn weather_sky_finish(eye:vec3<f32>,ray:vec3<f32>,cloud:vec4<f32>)->vec3<f32> {
    var result=cloud.rgb+cloud.a*sky_celestial(ray);
    result+=lightning_radiance()*(0.5+0.5*max(ray.y,0.0));
    return blowing_weather(rain_veil(result,eye,ray,160.0),eye,ray,160.0);
}

fn weather_sky(eye:vec3<f32>,ray:vec3<f32>)->vec3<f32> {
    return weather_sky_finish(eye,ray,weather_cloud_transport(eye,ray));
}
