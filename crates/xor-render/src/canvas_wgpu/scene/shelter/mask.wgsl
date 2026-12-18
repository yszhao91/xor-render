// 无栈BVH在世界米制渲染原点附近查询；F32存储只在世界精度准入后生成。
@group(0) @binding(9) var<storage, read> weather_shelters:array<u32>;
fn shelter_vec(i:u32)->vec3<f32>{
    return bitcast<vec3<f32>>(vec3<u32>(weather_shelters[i],weather_shelters[i+1u],weather_shelters[i+2u]));
}
fn shelter_leaf_exposure(world:vec3<f32>,row:u32)->vec2<f32>{
    let p=world-shelter_vec(row);
    let q=shelter_vec(row+4u);
    let qw=bitcast<f32>(weather_shelters[row+7u]);
    let local=(p+2.0*cross(q,cross(q,p)+qw*p))*shelter_vec(row+8u);
    let blend=bitcast<f32>(weather_shelters[row+11u]);
    let half_size=shelter_vec(row+12u);
    let flags=weather_shelters[row+3u];
    let shape=flags&3u;
    var d=0.0;
    if shape==0u{
        let edge=abs(local)-half_size;
        d=max(max(edge.x,edge.y),edge.z);
    }else{
        let axis=select(0.0,half_size.y-half_size.x,shape==2u);
        d=length(local-vec3<f32>(0,clamp(local.y,-axis,axis),0))-half_size.x;
    }
    var weight=1.0;
    if d<=0.0{
        weight=0.0;
        if blend>0.0{weight=1.0-clamp(-d/blend,0.0,1.0);}
    }
    let rain=select(1.0,weight,(flags&4u)!=0u);
    let sky=bitcast<f32>(weather_shelters[row+15u]);
    return vec2<f32>(rain,mix(sky,1.0,weight));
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
            if any(world<shelter_vec(start)) || any(world>shelter_vec(start+4u)){
                i=weather_shelters[start+3u];
            }else{
                let leaf=weather_shelters[start+7u];
                if leaf!=0u{
                    exposure*=shelter_leaf_exposure(world,shapes+(leaf-1u)*16u);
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
    var sum=vec4<f32>(0.0);
    var valid=0.0;
    // 方向灯与天气太阳吻合时，才有对应的单位太阳照度传递。夜间无附加读。
    let sun=scene.sky_sun.xyz;
    let offset=weather_shelters[start+11u];
    let enabled=offset!=0u && sun.y>0.0 && -dot(scene.directional_direction.xyz,sun)>=0.995
        && any(scene.directional_radiance.xyz>vec3<f32>(0.0));
    // 固定仰角 20° 四个方位与天顶。对 cos 入射项按高度正弦线性插值。
    let shift=vec3<u32>(select(6u,0u,sun.x>=0.0),select(18u,12u,sun.z>=0.0),24u);
    let zenith=clamp((sun.y-0.34202014)/(1.0-0.34202014),0.0,1.0);
    let horizontal=abs(sun.xz)/max(abs(sun.x)+abs(sun.z),0.00001);
    var weights=vec3<f32>(horizontal*(1.0-zenith),zenith)*clamp(sun.y/0.34202014,0.0,1.0);
    let octants=offset==0xffffffffu;
    var cardinal=0u;
    var diagonal=0u;
    if octants && enabled {
        // XZ 投影用主轴和斜轴的正系数分解，不求反三角函数。仰角按正弦分段插值。
        let m=abs(sun.xz);
        cardinal=7u*select(select(3u,2u,sun.z>=0.0),select(1u,0u,sun.x>=0.0),m.x>=m.y);
        diagonal=7u*(select(2u,0u,sun.x>=0.0)+select(1u,0u,sun.z>=0.0));
        let wedge=vec2<f32>(abs(m.x-m.y),1.41421356*min(m.x,m.y));
        let axis=wedge/max(wedge.x+wedge.y,0.00001);
        let top=clamp(2.0*sun.y-1.0,0.0,1.0);
        weights=vec3<f32>(axis*(1.0-top),top)*min(2.0*sun.y,1.0);
    }
    var solar=0.0;
    for(var i=0u;i<8u;i++){
        let delta=vec3<u32>(i&1u,(i>>1u)&1u,i>>2u);
        let xyz=base+delta;
        let index=xyz.x+size.x*(xyz.y+size.y*xyz.z);
        let row=start+12u+4u*index;
        var cell=vec4<f32>(0.0);
        if octants {
            cell=vec4<f32>(unpack2x16float(weather_shelters[row]),unpack2x16float(weather_shelters[row+1u]));
        }else{
            cell=vec4<f32>(shelter_vec(row),bitcast<f32>(weather_shelters[row+3u]));
        }
        if cell.a>=0.0 {
            let axis=select(1.0-frac,frac,delta!=vec3<u32>(0u));
            let w=axis.x*axis.y*axis.z;
            sum+=cell*w;
            valid+=w;
            if enabled {
                var t=vec3<f32>(0.0);
                if octants {
                    let a=weather_shelters[row+2u];
                    let b=weather_shelters[row+3u];
                    let q=vec3<u32>(a>>cardinal,b>>diagonal,(a>>28u)|((b>>28u)<<4u))&vec3<u32>(127u);
                    t=vec3<f32>(q)*(1.0/127.0);
                }else{
                    let q=(vec3<u32>(weather_shelters[offset+index])>>shift)&vec3<u32>(63u);
                    t=vec3<f32>(q)*(1.0/63.0);
                }
                solar+=w*dot(t*t,weights);
            }
        }
    }
    if valid<=0.0 {return SkyTransfer();}
    // 一个格宽的边缘过渡。靠近地下空格时剔除无效邻点并重新归一。
    return SkyTransfer(sum/valid,smoothstep(0.0,1.0,edge)*smoothstep(0.0,0.05,valid),solar/valid,octants);
}
