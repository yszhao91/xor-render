@group(0) @binding(0) var<storage,read> source:array<f32>;
@group(0) @binding(1) var<storage,read_write> words:array<u32>;
@group(0) @binding(2) var<storage,read_write> floats:array<f32>;
var<private> counter:u32;
fn bump()->f32 { counter+=1u;return f32(counter); }
@compute @workgroup_size(1) fn main() {
    let x=source[0];let y=source[1];let z=source[2];
    let ints_signed=vec4i(i32(x*512.0),i32(y*512.0),i32(z*512.0),i32(-z*512.0));
    let ints_unsigned=vec4u(u32(abs(x)*2048.0),u32(abs(y)*2048.0),u32(z*2048.0),0u);
    let sn4=pack4x8snorm(vec4f(x,y,z,-z));let un4=pack4x8unorm(vec4f(x,y,z,-z));
    let sn2=pack2x16snorm(vec2f(x,y));let un2=pack2x16unorm(vec2f(x,y));
    let half2=pack2x16float(vec2f(x,y));
    words[0]=sn4;words[1]=un4;words[2]=sn2;words[3]=un2;words[4]=half2;
    words[5]=pack4xI8(ints_signed);words[6]=pack4xU8(ints_unsigned);
    words[7]=pack4xI8Clamp(ints_signed);words[8]=pack4xU8Clamp(ints_unsigned);
    words[9]=u32(unpack4xI8(words[7]).y);words[10]=unpack4xU8(words[8]).z;
    counter=0u;
    // 固定WGSL11.2也规定实参左到右；显式let继续保留同一可观测副作用顺序。
    let first=bump();let second=bump();floats[17]=select(first,second,false);
    words[11]=counter;words[12]=u32(select(vec2i(-3,9),vec2i(8,-2),vec2<bool>(true,false)).x);
    floats[0]=cosh(x);floats[1]=sinh(x);floats[2]=tanh(x);
    floats[3]=acosh(x+1.0);floats[4]=asinh(x);floats[5]=atanh(x);
    floats[6]=fma(x,y,z);
    floats[7]=faceForward(vec3f(x,y,z),vec3f(0,-1,0),vec3f(0,1,0)).x;
    floats[8]=reflect(vec3f(x,y,z),vec3f(0,1,0)).y;
    floats[9]=refract(vec2f(0,-1),vec2f(0,1),x).y;
    floats[10]=quantizeToF16(x);floats[11]=select(vec2f(x,y),vec2f(y,z),true).y;
    floats[12]=unpack4x8snorm(sn4).y;floats[13]=unpack4x8unorm(un4).x;
    floats[14]=unpack2x16snorm(sn2).y;floats[15]=unpack2x16unorm(un2).x;
    floats[16]=unpack2x16float(half2).y;
}
