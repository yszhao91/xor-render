// 以同一个偏移准备对应行和列。边界夹回本视图，越界权重仍为零。
struct FilterAxis {
    at: vec2<i32>,
    valid: vec2<bool>,
    uv: vec2<f32>,
}
fn filter_axis(pos:vec2<i32>)->FilterAxis {
    let at=clamp(pos,vec2<i32>(ao.rect.xy),vec2<i32>(ao.rect.xy + ao.rect.zw)-1);
    let uv=(vec2<f32>(at)+vec2(0.5)-vec2<f32>(ao.rect.xy))/vec2<f32>(ao.rect.zw);
    return FilterAxis(at,pos==at,uv);
}

fn filter_tap(col:FilterAxis,row:FilterAxis,p:vec3<f32>,n:vec3<f32>,delta:vec2<i32>)->vec2<f32>{
    let at=vec2<i32>(col.at.x,row.at.y);
    let qn=normal_at(at);
    let valid=col.valid.x & row.valid.y & covered(qn);
    let depth=textureLoad(surface_depth,at,0).x;
    let h=ao.inverse_view_projection * vec4(col.uv.x*2.0-1.0,1.0-row.uv.y*2.0,select(1.0,depth,valid),1.0);
    let q=h.xyz/h.w;
