source:array[f32]=storage(group=0,binding=0,access="read")
output:array[f32]=storage(group=0,binding=1,access="read_write")

def projected(value:vec2)->vec2:
    parts=modf(value)
    parts.fract=parts.fract*2.0
    return parts.fract+parts.whole

@compute(workgroup_size=(1,1,1))
def main()->None:
    value=vec2(source[0],source[1])
    fraction=modf(value)
    fraction_copy=fraction
    fraction.fract+=vec2(1.0)
    exponent=frexp(value)
    exponent.exp+=ivec2(2)
    values=[modf(value),modf(-value)]
    array_copy=values
    values[1].whole+=vec2(1.0)
    projected_value=projected(value)
    output[0]=fraction_copy.fract.x
    output[1]=fraction_copy.fract.y
    output[2]=fraction.fract.x
    output[3]=fraction.fract.y
    output[4]=float(exponent.exp.x)
    output[5]=float(exponent.exp.y)
    output[6]=array_copy[1].whole.x
    output[7]=array_copy[1].whole.y
    output[8]=values[1].whole.x
    output[9]=values[1].whole.y
    output[10]=projected_value.x
    output[11]=projected_value.y
