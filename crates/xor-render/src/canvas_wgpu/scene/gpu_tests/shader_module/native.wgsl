struct Parameters { count:u32, bias:u32, padding:vec2<u32> }
@group(0) @binding(0) var<uniform> parameters:Parameters;
@group(0) @binding(1) var<storage,read> input_values:array<u32>;
@group(0) @binding(2) var<storage,read_write> output_values:array<u32>;
var<workgroup> tile:array<u32,8>;
@id(7) override GAIN:u32=3u;
@compute @workgroup_size(8)
fn main(@builtin(global_invocation_id) id:vec3<u32>, @builtin(local_invocation_index) lane:u32) {
    var value=0u;
    if id.x<parameters.count { value=input_values[id.x]; }
    tile[lane]=value;
    workgroupBarrier();
    if id.x<parameters.count { output_values[id.x]=tile[7u-lane]*GAIN+parameters.bias; }
}
