// 隔离场景调度和材质表，两个后端共享本入口、材质输入与生产 BRDF。位置单位 m。
struct SurfaceProbe {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) row: vec4f,
}
@vertex fn vs(@location(0) p:vec3f, @location(1) n:vec3f, @location(3) row:vec4f) -> SurfaceProbe {
    return SurfaceProbe(vec4f(p.x*(sqrt(3.0)*9.0/16.0), p.y*sqrt(3.0), 0.1, -p.z),normalize(n),p,row);
}
@fragment fn fs(i:SurfaceProbe) -> @location(0) vec4f {
    let base=vec3f(i.row.xy,0.8);
    let m=i.row.z;
    let r=i.row.w;
    let n=stable_normalize(i.n,vec3f(0,1,0));
    let v=unit_direction(-i.world);
    let l=vec3f(0,0,1);
    let h=unit_direction(v+l);
    let nl=clamp(dot(n,l),0.0,1.0);
    let nv=clamp(dot(n,v),0.0,1.0);
    // RESULT
}
