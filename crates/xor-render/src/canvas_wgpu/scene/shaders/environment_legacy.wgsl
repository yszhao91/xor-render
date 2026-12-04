// 低限制设备不声明额外纹理/Uniform；创建时冻结两种预览间接光 PSO。
override PREVIEW_AMBIENT: bool = true;

fn indirect_environment(
    base: vec3<f32>, normal: vec3<f32>, view: vec3<f32>,
    metallic: f32, roughness: f32, occlusion: f32, optics:SpecularSurface,
) -> vec3<f32> {
    if PREVIEW_AMBIENT {
        if scene.sky_moon.w>0.0 {return weather_indirect_lighting(base,normal,view,metallic,roughness,occlusion,optics);}
        return physical_reflectance(base) * (0.035 + 0.035 * max(normal.y, 0.0)) * (1.0 - metallic) * occlusion;
    }
    return vec3<f32>(0.0);
}
