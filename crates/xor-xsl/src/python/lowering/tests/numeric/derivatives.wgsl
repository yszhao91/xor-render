@vertex fn vs(@builtin(vertex_index) index:u32)->@builtin(position) vec4f {
    let positions=array(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3));
    return vec4f(positions[index],0,1);
}
@fragment fn fs_a(@builtin(position) p:vec4f)->@location(0) vec4f {
    let value=p.x*2.0+p.y*3.0;
    return vec4f(dpdxCoarse(value),dpdyCoarse(value),fwidthCoarse(value),dpdxFine(value));
}
@fragment fn fs_b(@builtin(position) p:vec4f)->@location(0) vec4f {
    let value=p.x*2.0+p.y*3.0;
    return vec4f(dpdyFine(value),fwidthFine(value),0,1);
}
