var<workgroup> flags:array<vec3<bool>,3>;
@group(0) @binding(0) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(3) fn main(@builtin(local_invocation_index) lane:u32){
 flags[lane]=vec3<bool>(lane==0u,lane==1u,lane==2u);
 workgroupBarrier();
 let value=flags[(lane+1u)%3u];
 output_values[lane*3u]=u32(value.x);output_values[lane*3u+1u]=u32(value.y);output_values[lane*3u+2u]=u32(value.z);
}
