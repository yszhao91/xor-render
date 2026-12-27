
// 一次几何光栅，三张 RGBA32Float 原样携带 12 个标量。UV 梯度来自同一三角形的辅助片元。
// 本试验的观察空间 z 正向，近面 0.1 m，故清屏的 z=0 是无歧义空像素。
struct PixelInputs {
    @location(0) pu:vec4f, @location(1) nv:vec4f, @location(2) gradients:vec4f,
}
@fragment fn write_inputs(v:Interpolated)->PixelInputs {
    return PixelInputs(vec4f(v.point,v.uv.x),vec4f(v.normal,v.uv.y),
                       vec4f(dpdxFine(v.uv),dpdyFine(v.uv)));
}
@fragment fn shade_pixels(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let p=vec2i(pos.xy);
    let pu=textureLoad(points,p,0);
    if pu.z==0.0 {discard;}
    let nv=textureLoad(normals,p,0);
    let g=textureLoad(colors,p,0);
    return shade(sample_surface(pu.xyz,nv.xyz,vec2f(pu.w,nv.w),g.xy,g.zw));
}
@fragment fn inline_once(v:Interpolated)->@location(0) vec4f {
    return shade(sample_surface(v.point,v.normal,v.uv,dpdxFine(v.uv),dpdyFine(v.uv)));
}
