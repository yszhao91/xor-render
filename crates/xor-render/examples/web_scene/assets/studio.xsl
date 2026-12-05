# xsl-language: python
# 同一表面产物供两个材质实例；参数沿原材质缓冲，世界纹理尺度为m。
def material():
    p = world_position()
    # 12 rad/m，对应约0.524 m条纹周期；缩放场景时仍按真实世界长度采样。
    bands = 0.5 + 0.5 * sin(p.y * 12.0)
    base = mix(param("base_color").rgb, vec3(0.7, 0.78, 0.86), bands * 0.25)
    return surface(base_color=base, metallic=param("metallic"), roughness=param("roughness"))
