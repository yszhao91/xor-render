# 无资源的两fragment入口，正规Fullscreen两附件；逐像素预期为常向量。
@vertex()
def vs(index:builtin[u32,"vertex_index"])->builtin[vec4,"position"]:
    positions=[vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0)]
    return vec4(positions[index],0.0,1.0)
@fragment()
def fs_a(p:builtin[vec4,"position"])->location[vec4,0]:
    value=p.x*2.0+p.y*3.0
    return vec4(dpdxCoarse(value),dpdyCoarse(value),fwidthCoarse(value),dpdxFine(value))
@fragment()
def fs_b(p:builtin[vec4,"position"])->location[vec4,0]:
    value=p.x*2.0+p.y*3.0
    return vec4(dpdyFine(value),fwidthFine(value),0.0,1.0)
