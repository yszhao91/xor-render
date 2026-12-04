struct Inner{@align(32) a:f32,b:f32}
struct Outer{x:f32,s:Inner}
@group(0) @binding(0) var<storage,read> input_values:Outer;
@group(0) @binding(1) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(1) fn main(){
 output_values[0]=bitcast<u32>(input_values.x);
 output_values[1]=bitcast<u32>(input_values.s.a);
 output_values[2]=bitcast<u32>(input_values.s.b);
}
