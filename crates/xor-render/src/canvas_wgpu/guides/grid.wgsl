// 近裁面与中间深度在齐次空间相交，避免远裁面反投影精度损失。
struct View {
    inv: mat4x4f,
    vp: mat4x4f,
    origin: vec4f,
    options: vec4f,
    world: vec4f,
    phase: array<vec4f,19>,
}
@group(0) @binding(0) var<uniform> frame: View;
@group(0) @binding(1) var depth: texture_depth_2d;
struct Quad { @builtin(position) clip: vec4f, @location(0) ndc: vec2f }
@vertex fn vertex(@builtin(vertex_index) i:u32) -> Quad {
    let p = vec2f(f32((i<<1u)&2u),f32(i&2u))*2.-1.;
    return Quad(vec4f(p,0.,1.),p);
}
fn coverage(uv:vec2f, dp:vec2f, size:f32, width:f32) -> f32 {
    let px=abs(fract(uv/size+0.5)-0.5)*size/max(dp,vec2f(1e-9));
    let w=(1.-smoothstep(vec2f(width-0.64),vec2f(width+0.64),px))*
        (1.-smoothstep(vec2f(0.13),vec2f(0.35),dp/size));
    return max(w.x,w.y);
}
@fragment fn grid(in:Quad)->@location(0) vec4f{
    let a=frame.inv*vec4f(in.ndc,1.,1.);
    let b=frame.inv*vec4f(in.ndc,0.5,1.);
    let q=a*(b.y+frame.world.y*b.w)-b*(a.y+frame.world.y*a.w);
    let safe=select(q.w,1e-22,abs(q.w)<1e-22);
    let p=q.xyz/safe;
    let proj=frame.vp*vec4f(p,1.);
    let z=proj.z/max(proj.w,1e-15);
    let uv=p.xz;
    let dp=sqrt(dpdx(uv)*dpdx(uv)+dpdy(uv)*dpdy(uv));
    // 以米为基准，三个十进制层在相邻十倍刻度间连续接力。
    let level=log2(max(max(dp.x,dp.y)*32.,1e-7))/log2(10.);
    let k=u32(clamp(floor(level)+7.,0.,16.));
    let step_m=frame.phase[k].z;
    let t=smoothstep(0.,1.,fract(level));
    let fine=coverage(uv+frame.phase[k].xy,dp,step_m,0.48);
    let mid=coverage(uv+frame.phase[k+1u].xy,dp,step_m*10.,mix(0.75,0.48,t));
    let major=coverage(uv+frame.phase[k+2u].xy,dp,step_m*100.,0.75);
    let minor=max(fine*(1.-t),mid);
    let accent=max(mid*(1.-t),major);
    let coord=vec2i(in.clip.xy);
    let nearest=textureLoad(depth,coord,0);
    if proj.w<=0. || z<0. || z>1. || abs(q.w)<1e-22 || z+abs(z)*1e-5<nearest {discard;}
    let px=abs(uv+frame.world.xz)/max(dp,vec2f(1e-10));
    let axes=1.-smoothstep(vec2f(0.35),vec2f(1.45),px);
    let slope=min(dp.x,dp.y)/max(max(dp.x,dp.y),1e-10);
    let fade=smoothstep(0.015,0.22,slope)*(1.-smoothstep(0.65,1.,length(uv-frame.origin.xz)/frame.options.y));
    let color=mix(mix(vec3f(0.40,0.51,0.62),vec3f(0.98,0.29,0.36),axes.y),vec3f(0.24,0.61,1.),axes.x);
    let alpha=max(0.22*minor+0.20*accent,0.86*max(axes.x,axes.y))*fade;
    return vec4f(select(color,pow(color,vec3f(2.2)),frame.options.x>0.),alpha);
}
