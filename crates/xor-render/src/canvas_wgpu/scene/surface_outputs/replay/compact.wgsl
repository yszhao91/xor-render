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

// 每组前两字是图元位集，第三字只在物理片段起点作计数器。
// 紧随其后的每个实例占两字，保留原 draw 和本段首图元的全局编号。
@compute @workgroup_size(8,8)
fn mark(@builtin(global_invocation_id) thread:vec3u) {
    if any(thread.xy>=textureDimensions(winners)) {return;}
    let key=textureLoad(winners,vec2i(thread.xy),0).xy;
    if key.x==0u {return;}
    atomicOr(&scratch[3u*(key.x-1u)+key.y/32u], 1u<<(key.y&31u));
}

// 每个 32 位字最多发出四条命令。若片段过碎，末段保留至最后一个可见位，
// 中间空隙由原逐像素身份测试排除。取反找首个零位，避免移位 32 导致环绕。
@compute @workgroup_size(64)
fn emit(@builtin(global_invocation_id) thread:vec3u) {
    let index=thread.x;
    let n=arrayLength(&groups);
    if index>=n {return;}
    let row=groups[index];
    for(var word=0u;word<2u;word++){
        var bits=atomicLoad(&scratch[index*3u+word]);
        for(var part=0u;bits!=0u;part++){
            let start=firstTrailingBit(bits);
            let stop=select(start+countTrailingZeros(~(bits>>start)),firstLeadingBit(bits)+1u,part==3u);
            let local=word*32u+start;
            let dst=8u*row.w+atomicAdd(&scratch[row.w*3u+2u],1u);
            let base=3u*n+2u*dst;
            atomicStore(&scratch[base],row.z);
            atomicStore(&scratch[base+1u],index*64u+local);
            commands[dst]=Draw((stop-start)*3u,1u,row.x+local*3u,0,dst);
            bits=select(bits&(0xffffffffu<<stop),0u,stop>=32u);
        }
    }
}
