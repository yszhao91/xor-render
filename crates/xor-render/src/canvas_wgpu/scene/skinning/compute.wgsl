// 原顶点18u32，不以vec3结构的对齐伪造72B；实际8影响完整消费。
struct Influence { joints:vec4<u32>,w0:vec4<f32>,w1:vec4<f32>,address:vec4<u32> }
struct Params { count:u32,groups_x:u32,vertex_count:u32,palette_count:u32 }
@group(0) @binding(0) var<storage,read> rest:array<u32>;
@group(0) @binding(1) var<storage,read> influences:array<Influence>;
@group(0) @binding(2) var<storage,read> palette:array<mat4x4<f32>>;
@group(0) @binding(3) var<storage,read_write> output:array<u32>;
@group(0) @binding(4) var<storage,read_write> positions:array<vec4<f32>>;
@group(0) @binding(5) var<uniform> params:Params;
@group(0) @binding(6) var<storage,read> morph:array<u32>;
fn morph3(offset:u32)->vec3<f32> { return vec3<f32>(bitcast<f32>(morph[offset]),bitcast<f32>(morph[offset+1]),bitcast<f32>(morph[offset+2])); }
fn morph_weight(offset:u32)->f32 { return palette[offset/16u][(offset%16u)/4u][offset%4u]; }
fn vector3(offset:u32)->vec3<f32> { return vec3<f32>(bitcast<f32>(rest[offset]),bitcast<f32>(rest[offset+1]),bitcast<f32>(rest[offset+2])); }
fn finite3(v:vec3<f32>)->bool { return all(abs(v)<=vec3<f32>(bitcast<f32>(0x7f7fffffu))); }
fn unit(v:vec3<f32>,fallback:vec3<f32>)->vec3<f32> {
    let size=max(max(abs(v.x),abs(v.y)),abs(v.z));
    if finite3(v) && size>0.0 { let n=v/size;return n*inverseSqrt(dot(n,n)); }
    return fallback;
}
fn store3(offset:u32,value:vec3<f32>) { output[offset]=bitcast<u32>(value.x);output[offset+1]=bitcast<u32>(value.y);output[offset+2]=bitcast<u32>(value.z); }
@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) group:vec3<u32>,@builtin(local_invocation_index) lane:u32) {
    let index=(group.y*params.groups_x+group.x)*64u+lane;
    if index>=params.count { return; }
    if params.palette_count==0u {
        if index<params.vertex_count && index<arrayLength(&positions) && index*18u+2u<arrayLength(&rest) {positions[index]=vec4<f32>(vector3(index*18u),1.0);}
        return;
    }
    if index>=arrayLength(&influences) { return; }
    let row=influences[index];let vertex=row.address.x;let first=vertex*18u;
    if vertex>=params.vertex_count || first+17u>=arrayLength(&rest) || first+17u>=arrayLength(&output) || vertex>=arrayLength(&positions) { return; }
    let weights=array<f32,8>(row.w0.x,row.w0.y,row.w0.z,row.w0.w,row.w1.x,row.w1.y,row.w1.z,row.w1.w);
    let total=dot(row.w0,vec4<f32>(1.0))+dot(row.w1,vec4<f32>(1.0));
    if total<=0.0 { return; }
    var matrix=mat4x4<f32>(vec4<f32>(0.0),vec4<f32>(0.0),vec4<f32>(0.0),vec4<f32>(0.0));
    for(var i=0u;i<8u;i++) {
        if weights[i]>0.0 {
            let joint=(row.joints[i/2u]>>((i%2u)*16u))&65535u;
            let slot=row.address.y+joint;
            if slot>=params.palette_count || slot>=arrayLength(&palette) { return; }
            matrix+=palette[slot]*(weights[i]/total);
        }
    }
    var original=vector3(first);var source_normal=vector3(first+3u);var source_tangent=vector3(first+14u);
    if row.address.z!=0u {
        let header=row.address.z-1u;
        if header+3u>=arrayLength(&morph) { return; }
        let count=morph[header];let vertices=morph[header+1u];let weight_base=morph[header+2u];let bank=morph[header+3u];
        if count==0u || count>64u || row.address.w>=vertices || weight_base+count>arrayLength(&palette)*16u { return; }
        for(var morph_index=0u;morph_index<count;morph_index++) {
            let delta=bank+(morph_index*vertices+row.address.w)*12u;
            if delta+11u>=arrayLength(&morph) { return; }
            let weight=morph_weight(weight_base+morph_index);
            original+=weight*morph3(delta);source_normal+=weight*morph3(delta+4u);source_tangent+=weight*morph3(delta+8u);
        }
    }
    let point=(matrix*vec4<f32>(original,1.0)).xyz;
    // CPU支持box预检已证明正常结果有限；仍防失配不能向所有消费者写NaN。
    if !finite3(point) { return; }
    for(var i=0u;i<18u;i++) { output[first+i]=rest[first+i]; }
    let magnitude=max(max(max(abs(matrix[0].x),abs(matrix[0].y)),abs(matrix[0].z)),max(max(max(abs(matrix[1].x),abs(matrix[1].y)),abs(matrix[1].z)),max(max(abs(matrix[2].x),abs(matrix[2].y)),abs(matrix[2].z))));
    let divisor=select(1.0,magnitude,magnitude>0.0);
    // 法线/切线只需要linear方向；先缩放避免cofactor二次乘法溢出。
    let a=matrix[0].xyz/divisor;let b=matrix[1].xyz/divisor;let c=matrix[2].xyz/divisor;
    let cof=mat3x3<f32>(cross(b,c),cross(c,a),cross(a,b));let det=dot(a,cross(b,c));
    let source_n=unit(source_normal,vec3<f32>(0.0,0.0,1.0));
    var normal=source_n;
    if abs(det)>0.0 { normal=unit((cof*source_n)*sign(det),source_n); }
    let source_t=source_tangent;
    let tangent_raw=a*source_t.x+b*source_t.y+c*source_t.z;
    let axis=select(vec3<f32>(1.0,0.0,0.0),vec3<f32>(0.0,1.0,0.0),abs(normal.x)>0.9);
    let tangent=unit(tangent_raw-normal*dot(normal,tangent_raw),unit(cross(axis,normal),vec3<f32>(1.0,0.0,0.0)));
    let handed=bitcast<f32>(rest[first+17u])*select(1.0,-1.0,det<0.0);
    store3(first,point);store3(first+3u,normal);store3(first+14u,tangent);output[first+17u]=bitcast<u32>(handed);
    positions[vertex]=vec4<f32>(point,1.0);
}
