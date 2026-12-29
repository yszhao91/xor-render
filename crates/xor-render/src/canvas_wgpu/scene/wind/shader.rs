//! 只改实际几何入口；shared scene_position保持raw以免previous错误套current相位。
pub(in crate::canvas_wgpu::scene) fn compose(mut source: String) -> String {
    let old = "    let position = scene_position(model, input.position, scene.view_projection);";
    assert!(source.contains(old), "实际Main/Surface必须共享scene_vertex");
    source=source.replace(old,"    let local = wind_current_frame(input.position,input.normal,input.tangent,model);\n    let position = scene_position(model, local.position, scene.view_projection);");
    source = source.replace(
        "normal_transform * input.normal",
        "normal_transform * local.normal",
    );
    source = source.replace(
        "tangent_transform * input.tangent.xyz",
        "tangent_transform * local.tangent.xyz",
    );
    source = source.replace(
        "shadow_position(model_matrix(instance), input.position)",
        "shadow_position(model_matrix(instance), wind_current_position(input.position,model_matrix(instance)))",
    );
    source=source.replace("scene_position(model_matrix(instance), input.position, scene.view_projection)","scene_position(model_matrix(instance), wind_current_position(input.position,model_matrix(instance)), scene.view_projection)");
    source = source.replace(
        "shadow_position(model, input.position)",
        "shadow_position(model, wind_current_position(input.position,model))",
    );
    // E79动态previous先用实际location14，随后才作用上一已提交风相位。
    for position in ["input.position", "input.previous_position.xyz"] {
        let old = format!(
            "scene_position(previous.model, {position}, motion_view.previous_view_projection)"
        );
        let new = format!(
            "scene_position(previous.model, wind_previous_position({position},previous.model), motion_view.previous_view_projection)"
        );
        source = source.replace(&old, &new);
    }
    source=source.replace("    let previous = previous_motion_sources[draw];","    if wind.state.y != 1u { return result; }\n    let previous = previous_motion_sources[draw];");
    let wind = include_str!("vertex.wgsl");
    if super::super::split_light::scheduled_frame() {
        source.push_str(&wind.replace("const WIND_LATE_AXIS=false;", "const WIND_LATE_AXIS=true;"));
    } else {
        source.push_str(wind);
    }
    source
}

#[cfg(test)]
#[test]
fn position_caster_links_local_and_cascade_direct_and_visible() {
    use crate::{
        canvas_wgpu::scene::{local_shadows, pipeline},
        production::SpecularAaMode,
    };
    let q = SpecularAaMode::GeometricAndTexture;
    for raw in [
        pipeline::shader_source_with_material_quality(true, true, true, q),
        pipeline::shader_source_with_material_quality(true, true, false, q),
        local_shadows::shader::source(true, q),
    ] {
        let src = compose(raw) + include_str!("shadow_position.wgsl");
        let module = wgpu::naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert!(src.contains("wind_current_position(input.position,model_matrix(instance))"));
    }
}
