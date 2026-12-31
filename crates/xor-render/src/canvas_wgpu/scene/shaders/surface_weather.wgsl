// 每片元只查一次遮蔽树。导出表面仅需降水，主图在晴天也要查询受光点的天空可见度。
// 只由完整地形表面专用管线在编译时打开，保留共享天空暴露与遮雨计算。
const TERRAIN_WEATHER_FAST=false;
var<private> weather_receiver:vec3<f32>;
var<private> weather_sky_visibility:f32=1.0;
var<private> weather_wetness:f32;
// 局地返照接收同一点的降水暴露，避免雨棚下干地仍使用室外湿土反照率。
var<private> ground_exposure:f32=1.0;
// 只由世界位置（m）决定的微洼地参数。动态厚度、暴露和风雨时间绝不进入静态地表。
fn ground_basin(p:vec2<f32>)->vec2<f32> {
    let basin=ground_noise(p*0.42)*0.68+ground_noise(p*1.7)*0.24+ground_noise(p*6.0)*0.08;
    return vec2<f32>(basin,smoothstep(0.19,0.81,basin));
}
fn weather_deposition(world:vec3<f32>,normal:vec3<f32>,slope_normal:vec3<f32>,unlit:f32,alpha_mode:f32,interaction:u32,lighting:bool)->vec4<f32> {
    var amounts=vec3<f32>(scene.weather_surface.zw,scene.weather_light.z);
    var result=vec4<f32>(0.0);
    let lit=unlit<=0.5 && (interaction&4u)==0u;
    // 透明面本身不沉积，但其间接光仍取决于地面的干湿、积雪和积尘。
    let weather_active=any(amounts!=vec3<f32>(0.0));
    let deposit=lit && alpha_mode != -2.0 && weather_active;
    let bounce=lighting && lit;
    let mask=select(0u,1u,deposit || (bounce && weather_active))|select(0u,2u,bounce);
    let shelter=weather_shelter_exposure(world,mask);
    if deposit {
        amounts *= shelter.x;
        // 决定滞水的坡度取实际表面方向，不能让扫描法线的每一粒砂都变成陡坡。
        let up=slope_normal.y;
        let retention=smoothstep(0.969,0.999,up);
        let p=world.xz;
        var wet=amounts.x*(0.3+0.7*smoothstep(-0.2,0.55,up));
        var pool=0.0;
        var snow=0.0;
        if wet>0.0 || amounts.y>0.0 {
            // 低频微洼地与颗粒尺度的复合蓄水阈值。该项只表征表面水膜，不参与水动力。
            let soil=ground_basin(p);
            let basin=soil.x;
            let moisture=soil.y;
            let thickness=amounts.y*(0.75+0.45*moisture);
            // 雪深为零时混合系数严格为零，湿润和积水仍按原顺序求值。
            if !TERRAIN_WEATHER_FAST || amounts.y>0.0 {
                snow=smoothstep(0.0,1.0,thickness)*smoothstep(0.26,0.86,0.75*up+0.25*normal.y);
            }
            let waterline=basin+0.48*wet-1.113;
            pool=smoothstep(-0.045,0.045,waterline)*retention*(1.0-snow);
            wet*=mix(0.44,1.0,moisture);
        }
        let dust=amounts.z*smoothstep(0.18,0.83,up)*(1.0-wet);
        result=vec4<f32>(max(wet,pool),snow,dust,pool);
    }
    ground_exposure=shelter.x;
    weather_receiver=world;
    weather_sky_visibility=shelter.y;
    weather_wetness=result.x;
    return result;
}
fn weather_albedo(base:vec3<f32>,deposition:vec4<f32>)->vec3<f32> {
    if TERRAIN_WEATHER_FAST && all(deposition==vec4<f32>(0.0)) {return base;}
    let damp = base * (1.0-0.50*deposition.x);
    // 保留表面纹理差异，尘土在湿润及覆雪时让位给水膜与雪层。
    let dusty = mix(damp,vec3<f32>(0.43,0.28,0.14),deposition.z*0.78);
    let grain = dot(base,vec3<f32>(0.2126,0.7152,0.0722));
    return mix(dusty,vec3<f32>(0.82,0.86,0.91)*(0.85+0.15*grain),deposition.y);
}
fn weather_roughness(dry:f32,deposition:vec4<f32>)->f32 {
    if TERRAIN_WEATHER_FAST && all(deposition==vec4<f32>(0.0)) {return dry;}
    let film = min(dry,0.09+0.23*dry);
    // 水膜只覆盖部分微表面。以 GGX 的 α=r² 混合，粗糙基底的凸部在潮湿时仍有散射。
    // 用干态粗糙度作覆盖率代理，不推断材质类别。真正的洼地积水仍由 w 独立接管。
    let coverage = deposition.x*(1.0-0.48*smoothstep(0.60,0.90,dry));
    let wet = select(dry,sqrt(mix(dry*dry,film*film,coverage)),coverage>0.0);
    return mix(mix(mix(wet,0.91,deposition.z),0.84,deposition.y),0.055,deposition.w);
}

// 近地雨滴在潮湿的朝上表面形成短暂环纹。0.5 m 单元中的波前半径不超过 0.14 m。
// 直接扰动受光法线，场景与导出共用；足迹过大时淡出以抑制远距离闪烁。
fn weather_ripple(world:vec3<f32>, original:vec3<f32>, deposition:vec4<f32>, dx:vec3<f32>, dy:vec3<f32>)->vec3<f32> {
    // 平静水面先抹平基底，雪层部分填平微凹槽。雨停仍保留镜面，环纹独立消失。
    if deposition.x+deposition.y<=0.0 {return original;}
    let planar=max(0.94*deposition.w,0.34*deposition.y);
    let n=stable_normalize(mix(original,vec3<f32>(0.0,1.0,0.0),planar),original);
    let intensity=scene.weather_surface.x*deposition.x*smoothstep(0.78,0.97,n.y);
    if intensity<=0.0 {return n;}
    let footprint=max(length(dx),length(dy));
    if footprint>=0.065 {return n;}
    let grid=world.xz*2.0;
    let key=vec3<i32>(vec2<i32>(floor(grid)),7);
    let age=fract(scene.shader_frame.x*1.9+weather_hash(key));
    let offset=vec2<f32>(weather_hash(key.yzx),weather_hash(key.zxy))-0.5;
    let delta=(fract(grid)-0.5-0.3*offset)*0.5;
    let r=length(delta);
    let phase=(r-0.14*age)/max(0.012,footprint);
    let wave=phase*exp(-phase*phase)*sin(3.14159*age)*(1.0-age);
    let slope=delta/max(0.001,r)*wave*intensity*(1.0-smoothstep(0.01,0.065,footprint));
    return normalize(n+vec3<f32>(slope.x,0.0,slope.y));
}
