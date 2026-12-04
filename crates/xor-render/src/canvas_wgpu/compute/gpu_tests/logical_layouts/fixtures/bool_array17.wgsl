var<workgroup> flags:array<bool,17>;
@group(0) @binding(0) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(17) fn main(@builtin(local_invocation_index) lane:u32){
 flags[lane]=(lane%3u)==0u;
 workgroupBarrier();
 output_values[lane]=u32(flags[(lane+5u)%17u]);
}
