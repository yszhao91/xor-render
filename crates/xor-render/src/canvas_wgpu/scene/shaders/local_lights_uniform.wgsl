// 无Fragment Storage档保留四灯；超过该数量在CPU预检明确拒绝。
fn local_lighting(initial:vec3<f32>,input: SceneOutput, base: vec3<f32>, normal: vec3<f32>, view: vec3<f32>,
    metallic: f32, roughness: f32,optics:SpecularSurface) -> vec3<f32> {
    var result=initial;
    for(var i=0u;i<min(scene.light_counts.x,4u);i+=1u) {
        if (input.interaction_lighting.y & scene.local_illumination_masks[i]) == 0u { continue; }
        result+=evaluate_local_light(input.world_position,base,normal,view,metallic,roughness,
            scene.local_positions_range[i],scene.local_directions_cone[i],scene.local_radiance_kind[i],optics)*local_shadow_visibility(i,input.world_position,normal);
    }
    return result;
}
