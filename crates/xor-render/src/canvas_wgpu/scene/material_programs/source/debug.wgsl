// 数据视图显示同一作者图有效值；其它模式仍沿原Depth/Normal/工具处理。
fn ag_debug_surface_color(author:AuthorSurface,input:SceneOutput,material:MaterialParams,
    sampled:vec4<f32>,normal:vec3<f32>,sampled_pbr:vec4<f32>,occlusion:f32)->vec3<f32> {
    let mode=debug_view_mode();
    if mode==3u && (author.connected&1u)!=0u {
        return material_reflectance(input.color.rgb,author.base,vec3<f32>(1.0));
    }
    if mode==4u && (author.connected&2u)!=0u {return vec3<f32>(clamp(author.metallic,0.0,1.0));}
    if mode==5u && (author.connected&4u)!=0u {return vec3<f32>(clamp(author.roughness,0.0,1.0));}
    return debug_surface_color(input,material,sampled,normal,sampled_pbr,occlusion);
}
