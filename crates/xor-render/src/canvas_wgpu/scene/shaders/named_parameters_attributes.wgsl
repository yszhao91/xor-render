// Attributes绑定同银行的512B局部view；d.x仍保真用于CPU绑定身份及分组。
@group(1) @binding(41) var<uniform> xsl_named_parameters:array<vec4<u32>,32>;
fn xsl_named_valid(d:vec4<u32>,expected:u32,token:vec2<u32>)->bool {
    return d.y==expected && d.y<=32u && all(d.zw==token);
}
fn xsl_named_cell(d:vec4<u32>,slot:u32)->vec4<u32> {
    if slot>=d.y || d.y>32u {return vec4<u32>(0u);}
    return xsl_named_parameters[slot];
}
