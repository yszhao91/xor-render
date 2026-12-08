# xsl-language: python
# 原UV为无量纲；8×8格，不按世界m宣称覆盖尺寸。
def material():
    coord = uv()
    checker = fract((floor(coord.x * 8.0) + floor(coord.y * 8.0)) * 0.5) * 2.0
    base = mix(param("base_color").rgb * 0.1, vec3(0.9, 0.7, 0.2), checker)
    return surface(base_color=base, metallic=param("metallic"), roughness=param("roughness"))
