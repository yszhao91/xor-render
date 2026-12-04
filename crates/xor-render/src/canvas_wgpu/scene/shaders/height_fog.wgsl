// Main与粒子共用显式数学核，只有此适配器消费Scene策略与几何坐标。
fn height_fog(world:vec3<f32>)->HeightFogValue {
    if (scene.light_counts.w&4u)!=0u || (scene.depth_grid.w&7u)!=0u {return HeightFogValue(1.0,vec3<f32>(0.0));}
    return fog_query(world,scene.camera_position,-view_direction(world),scene.fog_color_opacity,scene.fog_density_height,vec4<f32>(scene.fog_distance,0.0,0.0));
}
fn fog_surface_color(color:vec3<f32>,input:SceneOutput)->vec3<f32> {
    // 真实工具元信息bit2与debug保原颜色；世界Unlit并不等于编辑工具。
    if (input.interaction_lighting.x&4u)!=0u {return color;}
    let fog=height_fog(input.world_position);
    if fog.transmittance==1.0 {return color;}
    return fog.transmittance*color+fog.scattering;
}
