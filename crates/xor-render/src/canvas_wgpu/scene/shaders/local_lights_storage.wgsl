@group(0) @binding(5) var<storage,read> local_light_rows:array<LocalLight>;
@group(0) @binding(6) var<storage,read> local_light_mask:array<u32>;
// atomicOr只决定集合；按word及最低位递增，保持所有Fragment的源灯累加顺序。
fn local_lighting(initial:vec3<f32>,input: SceneOutput, base: vec3<f32>, normal: vec3<f32>, view: vec3<f32>,
    metallic:f32,roughness:f32,optics:SpecularSurface)->vec3<f32> {
    var result=initial;
    if scene.cluster_grid.w==0u {
        for(var i=0u;i<min(scene.light_counts.x,4u);i+=1u) {
            if (input.interaction_lighting.y & scene.local_illumination_masks[i]) == 0u { continue; }
            result+=evaluate_local_light(input.world_position,base,normal,view,metallic,roughness,
                scene.local_positions_range[i],scene.local_directions_cone[i],scene.local_radiance_kind[i],optics)*local_shadow_visibility(i,input.world_position,normal);
        }
        return result;
    }
    // 有分簇布局但没有活动局部灯时，避免访问片元所属的掩码页。
    if scene.light_counts.y==0u { return result; }
    let pixel=max(input.position.xy-scene.viewport_origin.xy,vec2<f32>(0.0));
    let tile=min(vec2<u32>(pixel)/32u,scene.cluster_grid.xy-vec2<u32>(1u));
    let first=(tile.y*scene.cluster_grid.x+tile.x)*scene.cluster_grid.z;
    var z_slice=0u;
    if scene.depth_grid.z!=0u {
        let depth=local_view_depth(input.world_position,scene.camera_position.xyz,scene.depth_forward.xyz);
        z_slice=local_depth_index(depth,scene.depth_slice,scene.depth_grid);
    }
    var length = scene.cluster_grid.z;
    var ids_first = 0u;
    var compact_offset = 0u;
    var compact = false;
    if scene.cluster_grid.w == 2u {
        let tiles = scene.cluster_grid.x * scene.cluster_grid.y;
        let cells = tiles * scene.depth_grid.x;
        let tile_index = tile.y * scene.cluster_grid.x + tile.x;
        let header_first = (tiles + scene.depth_grid.x) * scene.cluster_grid.z;
        let header = header_first + (z_slice * tiles + tile_index) * 4u;
        let tag = local_light_mask[header + 2u];
        if tag == 2u { return result; }
        if tag == 1u {
            compact = true;
            compact_offset = local_light_mask[header];
            length = local_light_mask[header + 1u];
            ids_first = header_first + cells * 4u;
        }
    }
    // Compact只跳过空word。word升序、bit最低位升序，HDR累加次序严格不变。
    for(var rank=0u;rank<length;rank+=1u) {
        var word = rank;
        if compact { word = local_light_mask[ids_first + compact_offset + rank]; }
        var bits=local_light_mask[first+word];
        if scene.depth_grid.z!=0u {
            bits=bits&local_light_mask[scene.depth_grid.y+z_slice*scene.cluster_grid.z+word];
        }
        while bits!=0u {
            let bit=countTrailingZeros(bits);
            let index=word*32u+bit;
            bits=bits&(bits-1u);
            if index>=scene.light_counts.y || index>=arrayLength(&local_light_rows) {continue;}
            let light=local_light_rows[index];
            if (input.interaction_lighting.y & light.layer_masks.x) == 0u { continue; }
            result+=evaluate_local_light(input.world_position,base,normal,view,metallic,roughness,
                light.position_range,light.direction_cone,light.radiance_kind,optics)*local_shadow_visibility(index,input.world_position,normal);
        }
    }
    return result;
}
