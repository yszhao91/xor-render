# xsl-language: python
# 法线无量纲；映射为材质颜色，仍走原PBR，不伪装成原始AOV。
def material():
    n = normalize(normal_world())
    base = n * 0.5 + vec3(0.5, 0.5, 0.5)
    return surface(base_color=base, metallic=param("metallic"), roughness=param("roughness"))
