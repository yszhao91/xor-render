//! 完整Module验收源；与独立GPU读回核同义，但本叶只建立纯语言合同。
pub(super) const COMPUTE: &str = r#"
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
"#;

pub(super) const MULTI: &str = r#"
@group(0) @binding(0) var<storage,read_write> left:array<u32>;
@group(0) @binding(1) var<storage,read> right:array<u32>;
@group(0) @binding(2) var<storage,read_write> second_only:array<u32>;
@group(0) @binding(3) var<storage,read_write> dead_only:array<u32>;
fn fill(value:ptr<function,u32>) { *value=right[0]; }
fn dead_helper() { dead_only[0]=9u; }
@compute @workgroup_size(1) fn first() {
    var value=0u;
    fill(&value);
    left[0]=value;
}
@compute @workgroup_size(1) fn second() { second_only[0]=4u; }
"#;
