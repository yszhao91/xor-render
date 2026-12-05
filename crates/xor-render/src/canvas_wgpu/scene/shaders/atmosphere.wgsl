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
fn sky_cloud_radiance()->vec3<f32> {
    return sky_cloud_ambient()+scene.weather_light.w*scene.celestial.yzw;
}
fn sky_upper_radiance(up:f32)->vec3<f32> {
    let day=sky_daylight();
    let clear=mix(vec3<f32>(0.56,0.64,0.77),vec3<f32>(0.14,0.29,0.49),sqrt(clamp(up,0.0,1.0)));
    let clear_sky=mix(vec3<f32>(0.0012,0.0025,0.0065),clear*mix(vec3<f32>(1.0),scene.celestial.yzw,0.35),day);
    let opacity=1.0-exp(-0.003*scene.cloud_layer.y*scene.cloud_layer.w);
    return mix(clear_sky,sky_cloud_radiance(),scene.cloud_layer.z*opacity);
}
fn sky_ambient(normal:vec3<f32>)->vec3<f32> {
    // 漫射半球中∫cos²/∫cos=2/3，地平面以下用低反照率的地面回弹。
    let upper=sky_upper_radiance(2.0/3.0);
    let lower=upper*vec3<f32>(0.16,0.13,0.10);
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
    let disk=(1.0-smoothstep(0.0042,0.0051,length(d-sun)))*26.0;
    var radiance=vec3<f32>(0.0012,0.0025,0.0065)+day*(scattered+disk*scene.celestial.yzw);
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
// 当前入射点和云顶(密度零)已经确定，Simpson只需沿太阳方向额外查询一次同一个源体。
// 50 km截断仍位于云层内时需要真实末端值；不把截断边界误认为云顶。
fn cloud_view_sample(point:vec3<f32>,sun_up:bool)->vec2<f32> {
    let sun=scene.sky_sun.xyz;
    let to_top=(scene.cloud_layer.x+scene.cloud_layer.y-point.y)/max(sun.y,1e-6);
    let length_m=clamp(to_top,0.0,50000.0);
    let taps=select(2u,3u,to_top>length_m);
    var local=0.0;var sum=0.0;
    // 一份密度取样体供主视线、太阳中点与截断末端复用，避免FXC内联多份三线性采样。
    for(var tap=0u;tap<taps;tap+=1u) {
        let sampled=weather_cloud_density(point+sun*(0.5*f32(tap)*length_m));
        if tap==0u {
            local=sampled;
            if local<=0.0 || !sun_up {break;}
        }
        sum+=select(1.0,4.0,tap==1u)*sampled;
    }
    return vec2<f32>(local,length_m*(0.003/6.0)*sum);
}
// 日光按HG相函数进入云体；二次漫散射只用已离开直射束的能量。日夜天空漫射保持独立。
fn sky_cloud_integral(background:vec3<f32>,eye:vec3<f32>,ray:vec3<f32>,start:f32,end:f32)->vec3<f32> {
    let count=u32(scene.sky_moon.w);let step=(end-start)/f32(count);
    let mu=clamp(dot(ray,scene.sky_sun.xyz),-1.0,1.0);
    let phase=mix(cloud_phase_hg(mu,0.2),cloud_phase_hg(mu,0.5),0.2);
    let sun_up=scene.sky_solar_illuminance>0.0 && scene.sky_sun.y>0.0;
    let beam=scene.sky_solar_illuminance*scene.celestial.yzw;
    let sky=sky_cloud_ambient();
    var scatter=vec3<f32>(0.0);var transmittance=1.0;
    for(var i=0u;i<count;i++){
        let point=eye+ray*(start+(f32(i)+0.5)*step);
        let sample=cloud_view_sample(point,sun_up);
        let density=sample.x;
        if density>0.0 {
            let opacity=1.0-exp(-density*0.003*step);
            var source=sky;
            if sun_up {
                let tau=sample.y;
                let transmission=exp(-tau);
                // 两流平均天空程长约1/cos(54.7°)=√3；地面半球沿用已有的低频环境基线。
                source=sky*(0.5+0.5*exp(-1.7320508*scene.sky_sun.y*tau));
                source+=beam*(phase*transmission+0.039788736*(1.0-transmission)*sqrt(transmission));
            }
            scatter+=transmittance*opacity*source;
            transmittance*=1.0-opacity;
            if transmittance<0.008 {break;}
        }
    }
    return scatter+transmittance*background;
}

fn weather_sky(eye:vec3<f32>,ray:vec3<f32>)->vec3<f32> {
    var result=sky_celestial(ray);
    if scene.cloud_layer.z*scene.cloud_layer.w>0.0 {
        let bottom=scene.cloud_layer.x-eye.y;let top=bottom+scene.cloud_layer.y;
        var start=0.0;var end=50000.0;
        if abs(ray.y)<0.00001 {
            if bottom>0.0 || top<0.0 {end=0.0;}
        } else {
            let t0=bottom/ray.y;let t1=top/ray.y;
            start=max(0.0,min(t0,t1));end=min(end,max(t0,t1));
        }
        if end>start {result=sky_cloud_integral(result,eye,ray,start,end);}
    }
    return result+lightning_radiance()*(0.5+0.5*max(ray.y,0.0));
}
