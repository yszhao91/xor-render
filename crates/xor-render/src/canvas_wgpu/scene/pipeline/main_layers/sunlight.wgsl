// 仅不透明默认光学。沿用同一对象身份、几何变换顺序、手性、HDR 和直接光核。
// 世界位置使用 m。压缩插值接口不改变标量精度。
struct SunSurface {
    @invariant @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) @interpolate(flat) route: u32,
}

@vertex fn vs_scene_visible(vertex: BasicInput) -> SunSurface {
    // 保持入口直接读取 instance_index，使 DX12 first_instance 修正可见。
    let draw = visible_draw_refs[visible_base.x + vertex.instance_slot];
    let i = load_instance(expand_BasicInput(vertex),draw);
    var v: SunSurface;
    if i.valid == 0u || !main_visible(i.layers,i.shadow_flags,scene.light_counts.z) {
        v.position = vec4f(2.0,2.0,2.0,1.0);
        return v;
    }
    let point = scene_position(model_matrix(i),vertex.position,scene.view_projection);
    v.position = point.clip;
    v.world = point.world.xyz;
    v.normal = normalize(mat3x3f(i.normal_0.xyz,i.normal_1.xyz,i.normal_2.xyz)*vertex.normal);
    var tint = i.tint.rgb;
    if (scene.light_counts.w & 9u) == 0u && (u32(i.normal_1.w) & 2u) != 0u {
        tint *= vec3f(0.35,1.25,2.0);
    }
    v.color = vertex.color.rgb * tint;
    // 唯一方向光的完整 32 位层测试每顶点只做一次。材质表单行 224 B，
    // 有效槽位必在低 31 位。越界槽饱和至无效行，保留片元 discard，不能回绕。
    let enabled = (i.lighting_layers & scene.directional_direction.mask) != 0u;
    v.route = min(i.material_slot, 0x7fffffffu) | select(0u, 0x80000000u, enabled);
    return v;
}

@fragment fn fs_scene(input: SunSurface, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let variance = geometric_specular_variance(input.normal);
    let material = load_material_slot(input.route & 0x7fffffffu);
    let emissive = material.emissive.rgb * material.emissive.w;
    if material.flags.x > 0.5 {
        return vec4f(encode_hdr(debug_tool_color(input.color * material.base_color.rgb + emissive)),1.0);
    }
    let face = select(input.normal,-input.normal,material.flags.y > 0.5 && !front);
    let normal = stable_normalize(face,vec3f(0.0,1.0,0.0));
    let view = view_direction(input.world);
    let metallic = clamp(material.pbr.x,0.0,1.0);
    let roughness = filtered_specular_roughness(clamp(material.pbr.y,0.04,1.0),variance);
    let base = material_reflectance(input.color,material.base_color.rgb,vec3f(1.0));
    var lit = emissive;
    if (input.route & 0x80000000u) != 0u
        && any(scene.directional_radiance.xyz > vec3f(0.0)) {
        let directional = normalize(-scene.directional_direction.xyz);
        thin_direct_share = select(0.0,1.0,material.coverage.w==1u);
        let nl = dot(normal,directional);
        if dot(normal,view)>0.0 && (nl>0.0 || (thin_direct_share>0.0 && nl<0.0)) {
            lit += evaluate_light(base,normal,view,directional,scene.directional_radiance.xyz,
                metallic,roughness,material_specular(material));
        }
    }
    return vec4f(encode_hdr(lit),1.0);
}
