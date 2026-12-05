// 无栈BVH在世界米制渲染原点附近查询；F32存储只在世界精度准入后生成。
@group(0) @binding(9) var<storage, read> weather_shelters:array<u32>;
fn shelter_vec(i:u32)->vec3<f32>{
    return bitcast<vec3<f32>>(vec3<u32>(weather_shelters[i],weather_shelters[i+1u],weather_shelters[i+2u]));
}
fn shelter_leaf_exposure(world:vec3<f32>,row:u32)->f32{
    let p=world-shelter_vec(row);
    let q=shelter_vec(row+4u);
    let qw=bitcast<f32>(weather_shelters[row+7u]);
    let local=(p+2.0*cross(q,cross(q,p)+qw*p))*shelter_vec(row+8u);
    let blend=bitcast<f32>(weather_shelters[row+11u]);
    let half_size=shelter_vec(row+12u);
    let shape=weather_shelters[row+3u];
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
    return weight;
}
fn weather_shelter_exposure(world:vec3<f32>)->f32{
    var exposure=1.0;
    if (scene.light_counts.w&32u)!=0u{
        let count=weather_shelters[0];
        let shapes=weather_shelters[1];
        var i=0u;
        while i<count && exposure>0.0{
            let start=4u+i*8u;
            if any(world<shelter_vec(start)) || any(world>shelter_vec(start+4u)){
                i=weather_shelters[start+3u];
            }else{
                let leaf=weather_shelters[start+7u];
                if leaf!=0u{exposure*=shelter_leaf_exposure(world,shapes+(leaf-1u)*16u);}
                i+=1u;
            }
        }
    }
    return exposure;
}
