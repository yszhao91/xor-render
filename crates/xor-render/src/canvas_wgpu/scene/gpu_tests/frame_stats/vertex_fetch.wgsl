// 与对照板相同的米制坐标、视场和宽高比。条件丢弃在本输入上永不发生。
struct Out {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) color: vec4f,
}
@vertex fn vs(@location(0) p:vec3f, @location(1) n:vec3f, @location(3) c:vec4f) -> Out {
    return Out(vec4f(p.x * (sqrt(3.0)*9.0/16.0), p.y * sqrt(3.0), 0.1, -p.z), n, c);
}
fn shade(v:Out) -> vec4f {return vec4f(v.color.rgb * normalize(v.n).z, v.color.a);}
@fragment fn fs(v:Out) -> @location(0) vec4f {return shade(v);}
@fragment fn fs_mask(v:Out) -> @location(0) vec4f {
    if v.color.a<0.5 {discard;}
    return shade(v);
}
