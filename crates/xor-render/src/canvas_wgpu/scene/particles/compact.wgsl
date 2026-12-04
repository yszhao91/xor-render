// 独立dispatch只在simulate后读取；计数已由真实clearBuffer归零。
struct Particle { position_age:vec4<f32>, velocity_life:vec4<f32>, color:vec4<f32>, shape:vec4<f32> }
struct Args { vertex_count:u32, instance_count:atomic<u32>, first_vertex:u32, first_instance:u32 }
@group(0) @binding(0) var<storage,read> particles:array<Particle>;
@group(0) @binding(1) var<storage,read_write> live:array<u32>;
@group(0) @binding(2) var<storage,read_write> args:Args;
@compute @workgroup_size(64)
fn compact(@builtin(global_invocation_id) invocation:vec3<u32>) {
    let index=invocation.x;
    if(index>=arrayLength(&particles)) { return; }
    if(particles[index].position_age.w>=0.0) {
        let slot=atomicAdd(&args.instance_count,1u);
        // 每source最多一次且输出与source同capacity，不能写越界。
        if(slot<arrayLength(&live)) { live[slot]=index; }
    }
}
