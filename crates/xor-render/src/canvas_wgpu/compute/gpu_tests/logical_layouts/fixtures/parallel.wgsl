struct Flags{a:bool,b:bool,c:bool,d:bool,e:bool}
var<workgroup> flags:array<Flags,8>;
@group(0) @binding(0) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32){
 flags[lane].a=(lane&1u)==0u; flags[lane].b=(lane&1u)!=0u;
 flags[lane].c=true; flags[lane].d=false; flags[lane].e=lane<4u;
 workgroupBarrier();
 output_values[lane*5u]=u32(flags[lane].a); output_values[lane*5u+1u]=u32(flags[lane].b);
 output_values[lane*5u+2u]=u32(flags[lane].c); output_values[lane*5u+3u]=u32(flags[lane].d);
 output_values[lane*5u+4u]=u32(flags[lane].e);
}
