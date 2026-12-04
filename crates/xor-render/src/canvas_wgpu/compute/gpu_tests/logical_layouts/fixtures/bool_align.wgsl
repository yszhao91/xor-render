struct S{@align(16) a:bool,b:bool}

var<workgroup> flags:array<S,5>;
@group(0) @binding(0) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(5) fn main(@builtin(local_invocation_index) lane:u32){
 flags[lane].a=(lane&1u)==0u;flags[lane].b=lane>=2u;
 workgroupBarrier();
 let value=flags[(lane+1u)%5u];
 output_values[lane*2u]=u32(value.a);output_values[lane*2u+1u]=u32(value.b);
}
