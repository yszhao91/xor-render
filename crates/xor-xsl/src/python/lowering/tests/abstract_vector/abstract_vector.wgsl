enable f16;
const LARGE = vec2(16777217.0, 16777218.0);
const SMALL = vec2(16777216.0);
const DELTA = LARGE - SMALL;
const SINGLE: vec2f = DELTA;
const HALF = vec2h(DELTA + vec2(0.0009765625, 0.001953125));
const THREE = vec3(3.0);
const FOUR = vec4(2.0);
const UNIT = vec3f(THREE / vec3(3.0));
const WIDE = vec4f(FOUR * FOUR);
const FLIPPED: vec2f = -DELTA.yx;
const LANE = f32(DELTA[1]);
@group(0) @binding(0) var<storage, read_write> xv0: array<u32, 10>;

@compute @workgroup_size(1)
fn main() {
    xv0[0] = bitcast<u32>(SINGLE.x);
    xv0[1] = bitcast<u32>(SINGLE.y);
    xv0[2] = bitcast<u32>(f32(HALF.x));
    xv0[3] = bitcast<u32>(f32(HALF.y));
    xv0[4] = bitcast<u32>(UNIT.z);
    xv0[5] = bitcast<u32>(WIDE.w);
    xv0[6] = bitcast<u32>(FLIPPED.x);
    xv0[7] = bitcast<u32>(FLIPPED.y);
    xv0[8] = bitcast<u32>(LANE);
    xv0[9] = bitcast<u32>(16777217.0f - 16777216.0f);
}
