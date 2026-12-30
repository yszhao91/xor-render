// 每条笔画扩成包含解析抗锯齿余量的屏幕矩形。外描边和内色分别合批。
struct Out {
    @builtin(position) clip:vec4f,
    @location(0) local:vec2f,
    @location(1) @interpolate(flat) shape:vec4f,
    @location(2) @interpolate(flat) color:vec4f,
}
@vertex fn vs(@location(0) ends:vec4f,@location(1) style:vec4f,
  @location(2) color:vec4f,@builtin(vertex_index) i:u32)->Out{
    let index=array<u32,6>(0,1,2,2,1,3)[i%6u];
    let uv=vec2f(f32(index&1u),f32(index>>1u));
    let delta=ends.zw-ends.xy;
    let len=length(delta);
    let dir=select(vec2f(1.,0.),delta/max(len,1e-5),len>1e-5);
    let pad=style.x+2.2;
    let local=uv*vec2f(len+2.*pad,2.*pad)-pad;
    let pixel=ends.xy+dir*local.x+vec2f(-dir.y,dir.x)*local.y;
    let clip=pixel/frame.options.zw*vec2f(2.,-2.)+vec2f(-1.,1.);
    let edge=i>=6u;
    let rgb=select(color.rgb,pow(color.rgb,vec3f(2.2)),frame.options.x>0.);
    let shade=select(vec4f(rgb,color.a),vec4f(0.008,0.016,0.030,color.a*0.72),edge);
    return Out(vec4f(clip,0.,1.),local,vec4f(style.x+select(0.,1.,edge),style.y,style.z+select(0.,2.,edge),len),shade);
}
@fragment fn ink(in:Out)->@location(0) vec4f{
    let p=in.local;
    let r=in.shape.x;
    let len=in.shape.w;
    var dist=length(p-vec2f(clamp(p.x,0.,len),0.))-r;
    if in.shape.y==1. {
        let inside=in.shape.z;
        dist=max(length(p)-r, r-inside-length(p));
    }else if in.shape.y==2. {
        dist=max(-p.x,abs(p.y)-r*(1.-p.x/max(len,1e-4)));
    }else if in.shape.y==3. {
        let d=abs(p)-r+1.4;
        dist=length(max(d,vec2f(0.)))+min(0.,max(d.x,d.y))-1.4;
    }
    return vec4f(in.color.rgb,in.color.a*(1.-smoothstep(-0.74,0.74,dist)));
}
