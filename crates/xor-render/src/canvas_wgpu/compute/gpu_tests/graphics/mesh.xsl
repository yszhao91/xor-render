# xsl-language: python
# 顶点和颜色都来自真实VBO，不用vertex_index构造procedural全屏三角。
class Varyings:
    position:builtin[vec4,"position"]
    color:Annotated[vec4,location(0),interpolate("flat")]
@vertex()
def vs(position:location[vec3,0],color:location[vec4,1])->Varyings:
    return Varyings(vec4(position,1.0),color)
@fragment()
def fs(value:Varyings)->location[vec4,0]:
    return value.color
