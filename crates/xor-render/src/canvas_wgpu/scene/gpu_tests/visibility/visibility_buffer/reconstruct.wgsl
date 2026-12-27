// 从像素射线与三角形的齐次交点求透视正确权重，不读取邻居身份，也不重新光栅几何。
fn weights(a:vec4f,b:vec4f,c:vec4f,p:vec2f)->vec3f {
    let q=p*vec2f(2.0/2560.0,-2.0/1440.0)+vec2f(-1.0,1.0);
    let x=vec3f(a.x,b.x,c.x)-q.x*vec3f(a.w,b.w,c.w);
    let y=vec3f(a.y,b.y,c.y)-q.y*vec3f(a.w,b.w,c.w);
    let w=cross(x,y);
    return w/dot(w,vec3f(1.0));
}
@fragment fn reconstruct(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let id=textureLoad(ids,vec2i(pos.xy),0).xy;
    if id.x==0u {discard;}
    let k=3u*id.y;
    let a=vertex(indices[k],id.x-1u);
    let b=vertex(indices[k+1u],id.x-1u);
    let c=vertex(indices[k+2u],id.x-1u);
    let w=weights(a.clip,b.clip,c.clip,pos.xy);
    // 相同 2×2 导数组内奇数像素取反向差分，三次插值均来自同一原始图元。
    let sign=vec2f(1.0)-2.0*vec2f(vec2u(pos.xy)&vec2u(1u));
    let right=weights(a.clip,b.clip,c.clip,pos.xy+vec2f(sign.x,0.0));
    let down=weights(a.clip,b.clip,c.clip,pos.xy+vec2f(0.0,sign.y));
    let uv=mat3x2f(a.uv,b.uv,c.uv);
    let p=mat3x3f(a.point,b.point,c.point);
    let n=mat3x3f(a.normal,b.normal,c.normal);
    return shade(sample_surface(p*w,n*w,uv*w,(uv*right-uv*w)*sign.x,(uv*down-uv*w)*sign.y));
}
