enable("f16")
subtle = bitcast[vec2h](u32(0x80000001))
assert bitcast[u32](subtle) == u32(0x80000001)
mode: u32 = override(u32(0x3555b400),id=7)
choice_low: u32 = override(bitcast[u32](bitcast[vec2h](mode)))
input: array[u32,4] = storage(group=0,binding=0,access="read")
half_input: array[vec4h,1] = storage(group=0,binding=1,access="read")
output: array[u32,8] = storage(group=0,binding=2,access="read_write")
half_output: array[vec2h,6] = storage(group=0,binding=3,access="read_write")

@compute(workgroup_size=(1,1,1))
def main() -> None:
    a = bitcast[vec2h](input[0])
    b = bitcast[vec4h](uvec2(input[1],input[2]))
    c = bitcast[vec2h](bitcast[i32](input[3]))
    d = bitcast[vec2h](bitcast[f32](input[3]))
    h = half_input[0]
    packed = bitcast[uvec2](b)
    from_i = bitcast[ivec2](h)
    from_f = bitcast[vec2](h)
    output[0] = bitcast[u32](a)
    output[1] = packed.x
    output[2] = packed.y
    output[3] = bitcast[u32](bitcast[i32](c))
    output[4] = bitcast[u32](bitcast[f32](d))
    output[5] = bitcast[u32](from_i.x)
    output[6] = bitcast[u32](from_f.y)
    output[7] = choice_low
    half_output[0] = a
    half_output[1] = b.xy
    half_output[2] = b.zw
    half_output[3] = c
    half_output[4] = d
    half_output[5] = bitcast[vec2h](choice_low)
