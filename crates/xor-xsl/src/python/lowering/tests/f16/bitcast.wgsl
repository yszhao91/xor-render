enable f16;
const subtle = bitcast<vec2h>(0x80000001u);
const_assert bitcast<u32>(subtle) == 0x80000001u;
@id(7) override mode: u32 = 0x3555b400u;
override choice_low: u32 = bitcast<u32>(bitcast<vec2h>(mode));
@group(0) @binding(0) var<storage, read> input: array<u32,4>;
@group(0) @binding(1) var<storage, read> half_input: array<vec4h,1>;
@group(0) @binding(2) var<storage, read_write> output: array<u32,8>;
@group(0) @binding(3) var<storage, read_write> half_output: array<vec2h,6>;

@compute @workgroup_size(1)
fn main() {
    let a = bitcast<vec2h>(input[0]);
    let b = bitcast<vec4h>(vec2u(input[1], input[2]));
    let c = bitcast<vec2h>(bitcast<i32>(input[3]));
    let d = bitcast<vec2h>(bitcast<f32>(input[3]));
    let h = half_input[0];
    let packed = bitcast<vec2u>(b);
    let from_i = bitcast<vec2i>(h);
    let from_f = bitcast<vec2f>(h);
    output[0] = bitcast<u32>(a);
    output[1] = packed.x;
    output[2] = packed.y;
    output[3] = bitcast<u32>(bitcast<i32>(c));
    output[4] = bitcast<u32>(bitcast<f32>(d));
    output[5] = bitcast<u32>(from_i.x);
    output[6] = bitcast<u32>(from_f.y);
    output[7] = choice_low;
    half_output[0] = a;
    half_output[1] = b.xy;
    half_output[2] = b.zw;
    half_output[3] = c;
    half_output[4] = d;
    half_output[5] = bitcast<vec2h>(choice_low);
}
