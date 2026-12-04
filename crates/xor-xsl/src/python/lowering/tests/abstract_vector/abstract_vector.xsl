enable("f16")
LARGE = abstract_vec2(abstract_float(16777217.0), abstract_float(16777218.0))
SMALL = abstract_vec2(abstract_float(16777216.0))
DELTA = LARGE - SMALL
SINGLE: vec2 = DELTA
HALF = vec2h(DELTA + abstract_vec2(abstract_float(0.0009765625), abstract_float(0.001953125)))
THREE = abstract_vec3(abstract_float(3.0))
FOUR = abstract_vec4(abstract_float(2.0))
UNIT = vec3(THREE / abstract_vec3(abstract_float(3.0)))
WIDE = vec4(FOUR * FOUR)
FLIPPED: vec2 = -DELTA.yx
LANE = f32(DELTA[1])
xv0: array[u32, 10] = storage(group=0, binding=0, access="read_write")

@compute(workgroup_size=(1,1,1))
def main() -> None:
    xv0[0] = bitcast[u32](SINGLE.x)
    xv0[1] = bitcast[u32](SINGLE.y)
    xv0[2] = bitcast[u32](f32(HALF.x))
    xv0[3] = bitcast[u32](f32(HALF.y))
    xv0[4] = bitcast[u32](UNIT.z)
    xv0[5] = bitcast[u32](WIDE.w)
    xv0[6] = bitcast[u32](FLIPPED.x)
    xv0[7] = bitcast[u32](FLIPPED.y)
    xv0[8] = bitcast[u32](LANE)
    xv0[9] = bitcast[u32](16777217.0 - 16777216.0)
