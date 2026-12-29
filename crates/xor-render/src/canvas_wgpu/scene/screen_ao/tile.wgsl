// 16×8 的输出共用 20×12 的世界位置、法线和可见度。边界线程也必须到达两个栅栏。
@group(0) @binding(4) var<storage,read_write> filtered_rows:array<u32>;
var<workgroup> world_vis:array<vec4f,240>;
var<workgroup> normals:array<vec4f,240>;
var<workgroup> result:array<f32,128>;

fn tile_weight(index:u32,p:vec3f,n:vec3f,delta:vec2i)->vec2f {
    let sample=world_vis[index];
    let no=normals[index];
    let valid=no.w>0.0;
    let q=sample.xyz;
    // XOR_BILATERAL_WEIGHT
    return vec2f(sample.w*w,w);
}

@compute @workgroup_size(16,8)
fn bilateral(@builtin(local_invocation_index) i:u32,@builtin(global_invocation_id) gid:vec3u,
    @builtin(workgroup_id) group:vec3u) {
    let extent=ao.rect.zw;
    for(var k=i;k<240u;k+=128u) {
        let pos=vec2i(group.xy*vec2u(16,8)+vec2u(k%20u,k/20u))-vec2i(2);
        let at=clamp(pos,vec2i(0),vec2i(extent)-vec2i(1));
        let no=normal_at(at);
        let valid=all(pos==at) & covered(no);
        let depth=textureLoad(surface_depth,at,0).x;
        let q=world(vec2f(at)+vec2f(0.5),select(1.0,depth,valid));
        world_vis[k]=vec4f(q,textureLoad(raw_ao,at,0).x);
        normals[k]=vec4f(normalize(select(vec3f(0,1,0),no,valid)),select(0.0,1.0,valid));
    }
    workgroupBarrier();
    let center=(i/16u)*20u+(i%16u)+42u;
    var value=1.0;
    if normals[center].w>0.0 {
        let p=world_vis[center].xyz;
        let n=normals[center].xyz;
        var sum=vec2f(0.0);
        // XOR_ORDERED_TAPS
        value=sum.x/max(sum.y,1e-10);
    }
    result[i]=value;
    workgroupBarrier();
    if (i&3u)==0u && all(gid.xy<extent) {
        let pitch=((extent.x+255u)/256u)*64u;
        filtered_rows[gid.y*pitch+gid.x/4u]=pack4x8unorm(vec4f(result[i],result[i+1u],result[i+2u],result[i+3u]));
    }
}
