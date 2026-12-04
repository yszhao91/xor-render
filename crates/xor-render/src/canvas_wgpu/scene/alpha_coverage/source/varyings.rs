//! 只在获准Storage源增加独立局部坐标和业务seed，旧属性布局/SceneParams不变。
pub(super) fn append(source: &str) -> String {
    let mut source = source.replace(
        "    shadow_flags: u32,\n}",
        "    shadow_flags: u32,\n    coverage_seed: vec4<u32>,\n}",
    );
    source = source.replace(
        "object_info.layer_data.y, object_info.layer_data.z);",
        "object_info.layer_data.y, object_info.layer_data.z, object_info.coverage_seed);",
    );
    source = source.replace("@location(7) @interpolate(flat) interaction_lighting: vec2<u32>,\n}",
        "@location(7) @interpolate(flat) interaction_lighting: vec2<u32>,\n    @location(8) coverage_local: vec3<f32>,\n    @location(9) @interpolate(flat) coverage_seed: vec2<u32>,\n}");
    source = source.replace(
        "vec3<f32>(0.0, 0.0, -1.0), vec2<u32>(0u));",
        "vec3<f32>(0.0, 0.0, -1.0), vec2<u32>(0u), vec3<f32>(0.0), vec2<u32>(0u));",
    );
    source = source.replace("    output.material_slot = instance.material_slot;",
        "    output.material_slot = instance.material_slot;\n    output.coverage_local = input.position;\n    output.coverage_seed = instance.coverage_seed.xy;");
    // AOV不含Motion时原9个location，含Motion时原12个；都追加独立两列。
    source = source.replace("@location(8) @interpolate(flat) source_id: u32,\n}",
        "@location(8) @interpolate(flat) source_id: u32,\n    @location(9) coverage_local: vec3<f32>,\n    @location(10) @interpolate(flat) coverage_seed: vec2<u32>,\n}");
    source = source.replace("@location(11) @interpolate(flat) motion_valid: u32,\n}",
        "@location(11) @interpolate(flat) motion_valid: u32,\n    @location(12) coverage_local: vec3<f32>,\n    @location(13) @interpolate(flat) coverage_seed: vec2<u32>,\n}");
    source = source.replace(
        "vec3<f32>(0.0, 0.0, -1.0), vec2<u32>(0u), 0u);",
        "vec3<f32>(0.0, 0.0, -1.0), vec2<u32>(0u), 0u, vec3<f32>(0.0), vec2<u32>(0u));",
    );
    source = source.replace(
        "vec4<f32>(0.0), vec4<f32>(0.0), 0u);",
        "vec4<f32>(0.0), vec4<f32>(0.0), 0u, vec3<f32>(0.0), vec2<u32>(0u));",
    );
    source = source.replace(
        "main.interaction_lighting, token);",
        "main.interaction_lighting, token, main.coverage_local, main.coverage_seed);",
    );
    source = source.replace("main.interaction_lighting, token, motion.previous_clip, main.position, motion.valid);",
        "main.interaction_lighting, token, motion.previous_clip, main.position, motion.valid, main.coverage_local, main.coverage_seed);");
    source = source.replace("vertex.bitangent, vertex.interaction_lighting);",
        "vertex.bitangent, vertex.interaction_lighting, vertex.coverage_local, vertex.coverage_seed);");
    source = source.replace("@location(2) @interpolate(flat) material_slot: u32,\n}",
        "@location(2) @interpolate(flat) material_slot: u32,\n    @location(3) coverage_local: vec3<f32>,\n    @location(4) @interpolate(flat) coverage_seed: vec2<u32>,\n}");
    source = source.replace(
        "vec4<f32>(0.0), 0.0, 0u);",
        "vec4<f32>(0.0), 0.0, 0u, vec3<f32>(0.0), vec2<u32>(0u));",
    );
    source = source.replace(
        "        instance.material_slot);",
        "        instance.material_slot, input.position, instance.coverage_seed.xy);",
    );
    source
}
