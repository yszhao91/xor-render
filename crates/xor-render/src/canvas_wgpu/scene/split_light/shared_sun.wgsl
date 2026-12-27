// 单次片元调用内的两个光照分量位于同一纹素。地址不同则重新读取。
// 两个分量独立执行原有的极差检查、插值和回退，不共享积分值。
var<private> sun_ready:bool;
var<private> sun_origin:vec2<i32>;
var<private> sun_a:vec4<f32>;
var<private> sun_b:vec4<f32>;
var<private> sun_c:vec4<f32>;
var<private> sun_d:vec4<f32>;
fn sun_prefetch(at:vec2<i32>) {
    if sun_ready && all(sun_origin==at) {return;}
    sun_origin=at;
    sun_a=textureLoad(sun_grid,at,0);
    sun_b=textureLoad(sun_grid,at+vec2<i32>(1,0),0);
    sun_c=textureLoad(sun_grid,at+vec2<i32>(0,1),0);
    sun_d=textureLoad(sun_grid,at+vec2<i32>(1,1),0);
    sun_ready=true;
}
fn sun_cached(p:vec2<i32>)->vec4<f32> {
    let delta=p-sun_origin;
    return select(select(sun_a,sun_b,delta.x==1),select(sun_c,sun_d,delta.x==1),delta.y==1);
}
