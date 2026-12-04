// 64B状态只由真实Compute写；冷输入无效时绝不借未提交candidate。
struct Particle { position_age:vec4<f32>, velocity_life:vec4<f32>, color:vec4<f32>, shape:vec4<f32> }
struct Control { counts:vec4<u32>, step:vec4<f32>, gravity:vec4<f32>, color:vec4<f32>, shape:vec4<f32>, seed:vec4<u32> }
@group(0) @binding(0) var<storage,read> previous:array<Particle>;
@group(0) @binding(1) var<storage,read_write> candidate:array<Particle>;
@group(0) @binding(2) var<uniform> control:Control;
fn hash(value:u32)->u32 {
    var x=value; x=(x^(x>>16u))*0x7feb352du; x=(x^(x>>15u))*0x846ca68bu; return x^(x>>16u);
}
fn random(value:u32)->f32 { return f32(hash(value)&0x00ffffffu)/16777216.0; }
@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) invocation:vec3<u32>) {
    let index=invocation.x;
    if(index>=control.counts.x) { return; }
    var p=Particle(vec4<f32>(0.0,0.0,0.0,-1.0),vec4<f32>(0.0),vec4<f32>(0.0),vec4<f32>(0.0));
    if(control.seed.z!=0u) { p=previous[index]; }
    if(p.position_age.w>=0.0) {
        for(var step_index=0u;step_index<control.counts.y;step_index+=1u) {
            p.position_age=vec4<f32>(p.position_age.xyz+p.velocity_life.xyz*control.step.x,p.position_age.w+control.step.x);
            p.velocity_life=vec4<f32>(p.velocity_life.xyz+control.gravity.xyz*control.step.x,p.velocity_life.w);
        }
        if(p.position_age.w>=p.velocity_life.w) { p.position_age.w=-1.0; }
    }
    let distance=(index+control.counts.x-control.seed.y)%control.counts.x;
    if(distance<control.counts.w) {
        let seed=(control.counts.z+distance)^control.seed.x;
        let phi=random(seed)*6.283185307179586;
        let cosine=mix(cos(control.step.w),1.0,random(seed^0x9e3779b9u));
        let sine=sqrt(max(0.0,1.0-cosine*cosine));
        let velocity=vec3<f32>(cos(phi)*sine,cosine,sin(phi)*sine)*control.step.z;
        let age=min(f32(control.counts.w-1u-distance)/max(control.shape.y,0.000001),f32(control.counts.y)*control.step.x);
        p.position_age=vec4<f32>(velocity*age+0.5*control.gravity.xyz*age*age,age);
        p.velocity_life=vec4<f32>(velocity+control.gravity.xyz*age,control.step.y);
        p.color=control.color; p.shape=control.shape;
        if(age>=control.step.y) { p.position_age.w=-1.0; }
    }
    // 非有限GPU算术丢弃该粒子，不将NaN写入主图或伪报存活。
    if(any(abs(p.position_age.xyz)>vec3<f32>(3.4e38)) || any(p.position_age.xyz!=p.position_age.xyz)) { p.position_age.w=-1.0; }
    candidate[index]=p;
}
