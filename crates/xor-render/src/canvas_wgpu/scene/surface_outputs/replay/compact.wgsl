// 一个像素只有一个获胜身份，先占组，再使用本物理片段自己的计数器。
// 记录与参数索引都是元素数。不能把多个页面各自从零开始的图元号直接混合。
@group(0) @binding(0) var winners:texture_2d<u32>;
@group(0) @binding(1) var<storage,read> groups:array<vec4u>;
@group(0) @binding(2) var<storage,read_write> scratch:array<atomic<u32>>;
struct Draw { count:u32, instances:u32, first:u32, base:i32, group:u32 }
@group(0) @binding(3) var<storage,read_write> commands:array<Draw>;

@compute @workgroup_size(8,8)
fn gather(@builtin(global_invocation_id) thread:vec3u) {
    if any(thread.xy>=textureDimensions(winners)) {return;}
    let key=textureLoad(winners,vec2i(thread.xy),0).x;
    if key==0u {return;}
    let index=key-1u;
    if atomicExchange(&scratch[index*2u],1u)!=0u {return;}
    let row=groups[index];
    let dst=row.w+atomicAdd(&scratch[row.w*2u+1u],1u);
    commands[dst]=Draw(row.y,1u,row.x,0,index);
}
