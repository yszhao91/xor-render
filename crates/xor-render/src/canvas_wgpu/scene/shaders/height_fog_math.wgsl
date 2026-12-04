// 唯一解析介质核：常色首域、真实几何米制距离，不读取/反解Reverse-Z深度。
struct HeightFogValue { transmittance:f32, scattering:vec3<f32> }
fn fog_phi(x:f32)->f32 {
    // [0,.125]六项Taylor的数学余项<8e-10，避免1-exp近零消减；0精确回1。
    if x<=0.125 {
        return 1.0+x*(-0.5+x*(1.0/6.0+x*(-1.0/24.0+x*(1.0/120.0-x/720.0))));
    }
    return (1.0-exp(-x))/x;
}
fn fog_optical_depth(start_height:f32,end_height:f32,interval:f32,parameters:vec4<f32>)->f32 {
    let lo=min(start_height,end_height)-parameters.z;
    let hi=max(start_height,end_height)-parameters.z;
    var homogeneous=0.0;
    if hi<=0.0 {homogeneous=interval;}
    else if lo<0.0 {let scale=max(-lo,hi);homogeneous=interval*((-lo/scale)/(hi/scale-lo/scale));}
    let exponential=max(0.0,interval-homogeneous);
    let exponent=parameters.y;
    let lower=max(lo,0.0);
    let difference=max(hi-lower,0.0);
    return parameters.x*(homogeneous+exponential*exp(-exponent*lower)*fog_phi(exponent*difference));
}
fn fog_query(world:vec3<f32>,camera:vec4<f32>,direction:vec3<f32>,color_opacity:vec4<f32>,density_height:vec4<f32>,distance_range:vec4<f32>)->HeightFogValue {
    if density_height.x<=0.0 || color_opacity.w<=0.0 {
        return HeightFogValue(1.0,vec3<f32>(0.0));
    }
    var distance=0.0;
    var origin_height=camera.y;
    if camera.w>0.5 {
        distance=max(dot(world-camera.xyz,direction),0.0);
        origin_height=world.y-direction.y*distance;
    } else {
        // 先缩放再求长度，避免有限大局部坐标的中间平方溢出。
        let delta=world-camera.xyz;
        let scale=max(max(abs(delta.x),abs(delta.y)),abs(delta.z));
        if scale>0.0 {distance=scale*length(delta/scale);}
    }
    let start=distance_range.x;
    let end=min(distance,distance_range.y);
    if end<=start {return HeightFogValue(1.0,vec3<f32>(0.0));}
    let first=origin_height+direction.y*start;
    let last=origin_height+direction.y*end;
    let optical_depth=clamp(fog_optical_depth(first,last,end-start,density_height),0.0,80.0);
    let opacity=min(1.0-exp(-optical_depth),color_opacity.w);
    return HeightFogValue(1.0-opacity,color_opacity.rgb*opacity);
}
