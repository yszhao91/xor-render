// Khronos双轴GGX/相关Smith；强度0由调用者精确复用原isotropic公式。
fn anisotropic_distribution(n:vec3<f32>,h:vec3<f32>,r:f32)->f32 {
    let nh=clamp(dot(n,h),0.0,1.0);if dot(n,h)<0.0{return 0.0;}
    let alpha=r*r;let at=mix(alpha,1.0,surface_lobes.strength*surface_lobes.strength);let ab=alpha;
    let p=at*ab;let f=vec3(ab*dot(surface_lobes.t,h),at*dot(surface_lobes.b,h),p*nh);
    let denominator=dot(f,f);if denominator<=0.0{return 0.0;}
    let ratio=p/denominator;return p*ratio*ratio/PI;
}
fn anisotropic_visibility_cosine(n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,r:f32)->f32 {
    let nv=clamp(dot(n,v),0.0,1.0);let nl=clamp(dot(n,l),0.0,1.0);
    if nv<=0.0||nl<=0.0{return 0.0;}
    let alpha=r*r;let at=mix(alpha,1.0,surface_lobes.strength*surface_lobes.strength);let ab=alpha;
    let vs=length(vec3(at*dot(surface_lobes.t,v),ab*dot(surface_lobes.b,v),nv));
    let ls=length(vec3(at*dot(surface_lobes.t,l),ab*dot(surface_lobes.b,l),nl));
    // 先约去NoL，避免grazing时V先溢出再乘零。
    return 0.5/(vs+(nv/nl)*ls);
}
fn anisotropic_reflection(n:vec3<f32>,v:vec3<f32>,r:f32)->vec3<f32> {
    if surface_lobes.strength==0.0{return reflect(-v,n);}
    let first=cross(surface_lobes.b,v);
    let bent=stable_normalize(cross(first,surface_lobes.b),n);
    let amount=pow(1.0-surface_lobes.strength*(1.0-r),4.0);
    let bn=stable_normalize(mix(bent,n,amount),n);
    return reflect(-v,bn);
}
