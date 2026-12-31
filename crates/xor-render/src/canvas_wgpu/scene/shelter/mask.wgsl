// 无栈BVH在世界米制渲染原点附近查询；F32存储只在世界精度准入后生成。
@group(0) @binding(9) var<storage, read> weather_shelters:array<u32>;
fn shelter_vec(i:u32)->vec3<f32>{
    return bitcast<vec3<f32>>(vec3<u32>(weather_shelters[i],weather_shelters[i+1u],weather_shelters[i+2u]));
}
fn shelter_leaf_exposure(world:vec3<f32>,row:u32,channels:u32)->vec2<f32>{
    let flags=weather_shelters[row+3u];
    let blocks=(flags&4u)!=0u;
    // 纯降水查询无需解码光学叶。受光面仍需保留遮雨结果供地面反照率使用。
    if channels==1u && !blocks{return vec2<f32>(1.0);}
    let p=world-shelter_vec(row);
    let q=shelter_vec(row+4u);
    var local=p;
    // 恒等旋转保持原坐标，包含 q.w = -1 的等价旋转。
    if any(q!=vec3<f32>(0.0)){
        let qw=bitcast<f32>(weather_shelters[row+7u]);
        local+=2.0*cross(q,cross(q,p)+qw*p);
    }
    local*=shelter_vec(row+8u);
    let shape=flags&3u;
    var d=0.0;
    if shape==0u{
        let edge=abs(local)-shelter_vec(row+12u);
        d=max(max(edge.x,edge.y),edge.z);
    }else{
        let radius=bitcast<f32>(weather_shelters[row+12u]);
        if shape==2u {
            let axis=bitcast<f32>(weather_shelters[row+13u])-radius;
            local.y-=clamp(local.y,-axis,axis);
        }
        d=length(local)-radius;
    }
    if d>0.0{return vec2<f32>(1.0);}
    let blend=bitcast<f32>(weather_shelters[row+11u]);
    let sky=bitcast<f32>(weather_shelters[row+15u]);
    var weight=0.0;
    if blend>0.0{weight=1.0-clamp(-d/blend,0.0,1.0);}
    return vec2<f32>(select(1.0,weight,blocks),mix(sky,1.0,weight));
}
// x 降水、y 天空间接光。一次命中累乘两种透过率，单个通道全遮挡不能截断另一通道。
fn weather_shelter_exposure(world:vec3<f32>,channels:u32)->vec2<f32>{
    var exposure=vec2<f32>(1.0);
    if channels!=0u && (scene.light_counts.w&32u)!=0u{
        let active_channels=weather_shelters[2]&channels;
        if active_channels==0u{return exposure;}
        let count=weather_shelters[0];
        let shapes=weather_shelters[1];
        var i=0u;
        while i<count {
            let start=4u+i*8u;
            // 上下界同在 32 B 节点内，合并布尔向量，避免短路分裂。
            if any((world<shelter_vec(start)) | (world>shelter_vec(start+4u))){
                i=weather_shelters[start+3u];
            }else{
                let leaf=weather_shelters[start+7u];
                if leaf!=0u{
                    exposure*=shelter_leaf_exposure(world,shapes+(leaf-1u)*16u,active_channels);
                    if ((active_channels&1u)==0u || exposure.x==0.0)
                        && ((active_channels&2u)==0u || exposure.y==0.0){break;}
                }
                i+=1u;
            }
        }
    }
    return exposure;
}

// 表尾只为漫反射着色读取。表按当前渲染原点编码，格心沿 X、Y、Z 依次展开。
struct SkyTransfer {
    value:vec4<f32>,
    coverage:f32,
    solar:f32,
    octants:bool,
}
fn weather_transfer(world:vec3<f32>)->SkyTransfer {
    if (scene.light_counts.w&32u)==0u {return SkyTransfer();}
    let start=weather_shelters[3];
    if start==0u {return SkyTransfer();}
    let uvw=(world-shelter_vec(start))*shelter_vec(start+4u);
    let size=vec3<u32>(weather_shelters[start+8u],weather_shelters[start+9u],weather_shelters[start+10u]);
    let extent=vec3<f32>(size);
    let margin=min(uvw,extent-uvw);
    let edge=min(margin.x,min(margin.y,margin.z));
    if edge<=0.0 {return SkyTransfer();}
    let p=clamp(uvw-0.5,vec3<f32>(0.0),extent-1.0);
    let base=min(vec3<u32>(p),size-vec3<u32>(2u));
    let frac=p-vec3<f32>(base);
    let sun=scene.sky_sun.xyz;
    let offset=weather_shelters[start+11u];
    let octants=offset==0xffffffffu;
    let enabled=offset!=0u && sun.y>0.0 && -dot(scene.directional_direction.xyz,sun)>=0.995
        && any(scene.directional_radiance.xyz>vec3<f32>(0.0));
    var shifts=vec3<u32>(0u);
    var weights=vec3<f32>(0.0);
    if enabled {
        let m=abs(sun.xz);
        if octants {
            // 主轴与对角轴交接处，发生切换的那一轴权重恰为零。天顶不依赖方位。
            let cardinal=select(select(3u,2u,sun.z>=0.0),select(1u,0u,sun.x>=0.0),m.x>=m.y);
            let diagonal=select(2u,0u,sun.x>=0.0)+select(1u,0u,sun.z>=0.0);
            shifts=vec3<u32>(7u*cardinal,7u*diagonal,0u);
            let wedge=vec2<f32>(abs(m.x-m.y),1.41421356*min(m.x,m.y));
            let top=clamp(2.0*sun.y-1.0,0.0,1.0);
            let axis=wedge/max(wedge.x+wedge.y,0.00001);
            weights=vec3<f32>(axis*(1.0-top),top)*min(2.0*sun.y,1.0);
        }else{
            // 仰角 20° 的旧版仅在显式五向表上解码。
            shifts=vec3<u32>(select(6u,0u,sun.x>=0.0),select(18u,12u,sun.z>=0.0),24u);
            let zenith=clamp((sun.y-0.34202014)/(1.0-0.34202014),0.0,1.0);
            let horizontal=m/max(m.x+m.y,0.00001);
            weights=vec3<f32>(horizontal*(1.0-zenith),zenith)*clamp(sun.y/0.34202014,0.0,1.0);
        }
    }
    // X 邻点共用起点与 Y、Z 权重。两种存储格式均按 X、Y、Z 的顺序累加。
    let plane=size.x*size.y;
    let first=base.x+base.y*size.x+base.z*plane;
    let left=vec2<f32>(1.0-frac.x,frac.x);
    let lower=left*(1.0-frac.y);
    let upper=left*frac.y;
    var acc=ProbeSum();
    if octants {
        // 每层同时给出两条 X 边的地址，跨 Z 仍按原序逐点累加。
        let row=start+12u+4u*first;
        for(var z=0u;z<2u;z++){
            let layer=row+4u*z*plane;
            let wz=select(1.0-frac.z,frac.z,z==1u);
            probe_pair(layer,lower*wz,shifts,weights,enabled,&acc);
            probe_pair(layer+4u*size.x,upper*wz,shifts,weights,enabled,&acc);
        }
    }else{
        for(var pair=0u;pair<4u;pair++){
            let dy=(pair&1u)!=0u;
            let dz=pair>=2u;
            let index=first+select(0u,size.x,dy)+select(0u,plane,dz);
            let row=start+12u+4u*index;
            let w=select(lower,upper,dy)*select(1.0-frac.z,frac.z,dz);
            for(var dx=0u;dx<2u;dx++){
                let at=row+4u*dx;
                let sky=bitcast<f32>(weather_shelters[at+3u]);
                if sky>=0.0 {
                    acc.sum+=vec4<f32>(shelter_vec(at),sky)*w[dx];
                    acc.valid+=w[dx];
                    if enabled {
                        let q=(vec3<u32>(weather_shelters[offset+index+dx])>>shifts)&vec3<u32>(63u);
                        let t=vec3<f32>(q)*(1.0/63.0);
                        acc.solar+=w[dx]*dot(t*t,weights);
                    }
                }
            }
        }
    }
    if acc.valid<=0.0 {return SkyTransfer();}
    // 边缘仍按格宽渐变，全部空格仍回原环境。无回弹色时不触发后续局部云影密度查询。
    if all(acc.sum.rgb==vec3<f32>(0.0)) {acc.solar=0.0;}
    return SkyTransfer(acc.sum/acc.valid,smoothstep(0.0,1.0,edge)*smoothstep(0.0,0.05,acc.valid),
        acc.solar/acc.valid,octants);
}
fn probe_sky(row:u32)->vec4<f32>{
    return vec4<f32>(unpack2x16float(weather_shelters[row]),unpack2x16float(weather_shelters[row+1u]));
}
fn probe_solar(row:u32,shifts:vec3<u32>,weights:vec3<f32>)->f32{
    let a=weather_shelters[row+2u];
    let b=weather_shelters[row+3u];
    let q=vec3<u32>(a>>shifts.x,b>>shifts.y,(a>>28u)|((b>>28u)<<4u))&vec3<u32>(127u);
    let t=vec3<f32>(q)*(1.0/127.0);
    return dot(t*t,weights);
}
struct ProbeSum {sum:vec4<f32>,valid:f32,solar:f32}
fn probe_pair(row:u32,w:vec2<f32>,shifts:vec3<u32>,weights:vec3<f32>,enabled:bool,acc:ptr<function,ProbeSum>) {
    let a=probe_sky(row);
    let b=probe_sky(row+4u);
    // 空格方向系数已打包成零，两个端点各自剔除天空无效项及权重，无需再分支。
    let wt=select(vec2<f32>(0.0),w,vec2<f32>(a.a,b.a)>=vec2<f32>(0.0));
    (*acc).sum+=a*wt.x;
    (*acc).sum+=b*wt.y;
    (*acc).valid+=wt.x;
    (*acc).valid+=wt.y;
    if enabled {
        (*acc).solar+=wt.x*probe_solar(row,shifts,weights);
        (*acc).solar+=wt.y*probe_solar(row+4u,shifts,weights);
    }
}
