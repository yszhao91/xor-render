//! 局部探针只替换无限远specularradiance；材质图/Direct/Alpha/几何ABI保持原链。
pub(super) fn compose(mut source: String) -> String {
    let original_full = include_str!("../shaders/environment.wgsl");
    // 玻璃族已经在原环境源施加漫反射权重；替换时保留相同有限规范变换。
    let glass = !source.contains(original_full);
    let original = if glass {
        super::source_glass::indirect_energy(original_full)
    } else {
        original_full.to_owned()
    };
    assert_eq!(
        source.matches(original.as_str()).count(),
        1,
        "Probe必须接真正Full环境源"
    );
    let replacement = [
        include_str!("../shaders/reflection_probe_geometry.wgsl"),
        include_str!("../shaders/environment_probes.wgsl"),
        include_str!("../shaders/reflection_probe_sampling.wgsl"),
    ]
    .join("\n");
    let replacement = if glass {
        super::source_glass::indirect_energy(&replacement)
    } else {
        replacement
    };
    source = source.replace(&original, &replacement);
    let coat = include_str!("../shaders/clearcoat_environment.wgsl");
    if source.contains(coat) {
        source = source.replace(
            coat,
            include_str!("../shaders/clearcoat_environment_probes.wgsl"),
        );
    }
    let entry = "fn fs_scene(input: SceneOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {";
    assert_eq!(source.matches(entry).count(), 1);
    source = source.replace(entry, &format!("{entry}\n    probe_surface_position=input.world_position;\n    probe_surface_layers=input.interaction_lighting.y;"));
    source
}
