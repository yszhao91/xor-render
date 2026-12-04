// 有界OBB/Sphere视差校正。影响体同时作首层几何proxy，不声称真实遮挡/多次反射。
struct ReflectionProbeRow {
    world_to_probe_x: vec4<f32>,
    world_to_probe_y: vec4<f32>,
    world_to_probe_z: vec4<f32>,
    capture_radius: vec4<f32>,
    half_extents_blend: vec4<f32>,
    intensity_max_lod: vec4<f32>,
    shape_layer_ready: vec4<u32>,
}
struct ProbeDirection {
    direction: vec3<f32>,
    confidence: f32,
}
fn probe_finite3(v:vec3<f32>)->bool {
    return all(v==v)&&all(abs(v)<=vec3<f32>(3.402823466e38));
}
fn probe_unit(v:vec3<f32>)->vec3<f32> {
    let maximum=max(max(abs(v.x),abs(v.y)),abs(v.z));
    if !probe_finite3(v)||maximum==0.0{return vec3<f32>(0.0);}
    let scaled=v/maximum;
    return scaled*inverseSqrt(dot(scaled,scaled));
}
fn probe_direction(row:ReflectionProbeRow,position:vec3<f32>,reflection:vec3<f32>,layers:u32)->ProbeDirection {
    var result=ProbeDirection(vec3<f32>(0.0,0.0,1.0),0.0);
    if row.shape_layer_ready.z==0u||(row.shape_layer_ready.y&layers)==0u{return result;}
    let p=vec3<f32>(dot(row.world_to_probe_x,vec4<f32>(position,1.0)),dot(row.world_to_probe_y,vec4<f32>(position,1.0)),dot(row.world_to_probe_z,vec4<f32>(position,1.0)));
    let d=probe_unit(vec3<f32>(dot(row.world_to_probe_x.xyz,reflection),dot(row.world_to_probe_y.xyz,reflection),dot(row.world_to_probe_z.xyz,reflection)));
    if !probe_finite3(p)||all(d==vec3<f32>(0.0)){return result;}
    var hit=vec3<f32>(0.0);
    var interior=0.0;
    if row.shape_layer_ready.x==0u {
        let ext=row.half_extents_blend.xyz;
        let inset=ext-abs(p);
        if any(inset<vec3<f32>(0.0)){return result;}
        interior=min(min(inset.x,inset.y),inset.z);
        var t=3.402823466e38;
        for(var axis=0u;axis<3u;axis+=1u) {
            if d[axis]!=0.0 {
                let edge=select(-ext[axis],ext[axis],d[axis]>0.0);
                t=min(t,(edge-p[axis])/d[axis]);
            }
        }
        if t<0.0||t!=t||abs(t)>3.402823466e38{return result;}
        hit=p+d*t;
    } else {
        // 先按半径归一，避免合法大sphere的r*r/p*p溢出。
        let radius=row.capture_radius.w;
        let q=p/radius;
        if !probe_finite3(q){return result;}
        let radius2=dot(q,q);
        if radius2>1.0{return result;}
        interior=radius*(1.0-sqrt(max(radius2,0.0)));
        let b=dot(q,d);
        let remaining=max(1.0-radius2,0.0);
        let root=sqrt(b*b+remaining);
        // b>=0时用共轭式，避免靠近出射边界的两个相近正数相减。
        var distance=root-b;
        if b>=0.0&&root+b>0.0{distance=remaining/(root+b);}
        hit=(q+d*distance)*radius;
    }
    let direction=probe_unit(hit-row.capture_radius.xyz);
    if all(direction==vec3<f32>(0.0)){return result;}
    let blend=row.half_extents_blend.w;
    result.direction=direction;
    result.confidence=1.0;
    if blend>0.0{result.confidence=clamp(interior/blend,0.0,1.0);}
    return result;
}
