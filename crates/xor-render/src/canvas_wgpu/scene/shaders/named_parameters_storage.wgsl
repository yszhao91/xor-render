// 同G1原材质row描述的唯一银行；布局身份由Host完整digest准入。
@group(1) @binding(41) var<storage,read> xsl_named_parameters:array<vec4<u32>>;
fn xsl_named_valid(d:vec4<u32>,expected:u32,token:vec2<u32>)->bool {
    let length=arrayLength(&xsl_named_parameters);
    if d.y!=expected || d.y>32u || any(d.zw!=token) || d.x>length {return false;}
    return d.y<=length-d.x;
}
fn xsl_named_cell(d:vec4<u32>,slot:u32)->vec4<u32> {
    let length=arrayLength(&xsl_named_parameters);
    if slot>=d.y || d.y>32u || d.x>length {return vec4<u32>(0u);}
    if d.y>length-d.x {return vec4<u32>(0u);}
    return xsl_named_parameters[d.x+slot];
}
