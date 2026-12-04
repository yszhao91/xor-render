// 仅用于下一节点IR冷链接微验证；尚未编译，不是Xor Surface ABI或生产替代PBR。
fn authored_value(x:f32)->vec4<f32> {
    var parts=modf(vec2<f32>(x,-x));
    var original=parts;
    parts.whole.x+=2.0;
    var values=array(parts,original);
    values[1].fract.y=0.25;
    var exponent=frexp(x);
    exponent.exp+=1;
    return vec4<f32>(values[0].whole.x,original.whole.x,values[1].fract.y-original.fract.y,f32(exponent.exp));
}
