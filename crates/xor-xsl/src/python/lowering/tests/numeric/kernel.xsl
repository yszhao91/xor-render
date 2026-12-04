# xsl-language: python
# 三个原Host buffer，无脚本逐帧执行；GPU输出由独立oracle解码。
source:array[f32]=storage(group=0,binding=0,access="read")
words:array[u32]=storage(group=0,binding=1,access="read_write")
floats:array[f32]=storage(group=0,binding=2,access="read_write")
counter:u32=private()
def bump()->f32:
    global counter
    counter+=u32(1)
    return f32(counter)
@compute(workgroup_size=(1,1,1))
def main()->None:
    global counter
    x=source[0]
    y=source[1]
    z=source[2]
    ints_signed=ivec4(i32(x*512.0),i32(y*512.0),i32(z*512.0),i32(-z*512.0))
    ints_unsigned=uvec4(u32(abs(x)*2048.0),u32(abs(y)*2048.0),u32(z*2048.0),u32(0))
    sn4=pack4x8snorm(vec4(x,y,z,-z))
    un4=pack4x8unorm(vec4(x,y,z,-z))
    sn2=pack2x16snorm(vec2(x,y))
    un2=pack2x16unorm(vec2(x,y))
    half2=pack2x16float(vec2(x,y))
    words[0]=sn4
    words[1]=un4
    words[2]=sn2
    words[3]=un2
    words[4]=half2
    words[5]=pack4xI8(ints_signed)
    words[6]=pack4xU8(ints_unsigned)
    words[7]=pack4xI8Clamp(ints_signed)
    words[8]=pack4xU8Clamp(ints_unsigned)
    words[9]=u32(unpack4xI8(words[7]).y)
    words[10]=unpack4xU8(words[8]).z
    counter=u32(0)
    floats[17]=select(bump(),bump(),False)
    words[11]=counter
    words[12]=u32(select(ivec2(-3,9),ivec2(8,-2),bvec2(True,False)).x)
    floats[0]=cosh(x)
    floats[1]=sinh(x)
    floats[2]=tanh(x)
    floats[3]=acosh(x+1.0)
    floats[4]=asinh(x)
    floats[5]=atanh(x)
    floats[6]=fma(x,y,z)
    floats[7]=faceForward(vec3(x,y,z),vec3(0.0,-1.0,0.0),vec3(0.0,1.0,0.0)).x
    floats[8]=reflect(vec3(x,y,z),vec3(0.0,1.0,0.0)).y
    floats[9]=refract(vec2(0.0,-1.0),vec2(0.0,1.0),x).y
    floats[10]=quantizeToF16(x)
    floats[11]=select(vec2(x,y),vec2(y,z),True).y
    floats[12]=unpack4x8snorm(sn4).y
    floats[13]=unpack4x8unorm(un4).x
    floats[14]=unpack2x16snorm(sn2).y
    floats[15]=unpack2x16unorm(un2).x
    floats[16]=unpack2x16float(half2).y
