//! 可见组只改变提交粒度，沿用生产顶点、覆盖、深度与运动求值。
pub(super) fn link(source: String, count: bool, spans: bool) -> String {
    let mut src = super::visibility::link(source, true, count);
    src.push_str(
        include_str!("position.wgsl")
            .split_once("@vertex")
            .unwrap()
            .0,
    );
    src.push_str(include_str!("replay.wgsl"));
    if spans {
        // primitive_index 每条间接命令归零。平坦插值的全局首图元还原到预写的组号和局部号。
        let key = "vec2<u32>(vertex.source_motion_draw.z, triangle)";
        assert!(src.contains(key));
        src=src.replace(key,"vec2u((vertex.source_motion_draw.z>>6u)+1u, (vertex.source_motion_draw.z&63u)+triangle)")
            .replace("@location(6) draw: u32) -> ScreenSurfaceOutput {","@location(6) run: vec2u) -> ScreenSurfaceOutput {\n    let draw=run.x;")
            .replace("v.source_motion_draw.z = input.instance_slot + 1u;", "v.source_motion_draw.z = run.y;");
        assert!(src.contains("v.source_motion_draw.z = run.y;"));
    }
    src
}

#[cfg(test)]
#[test]
fn replay_keeps_actual_draw_for_motion_and_original_fragment_gradients() {
    use crate::{
        canvas::CanvasAuxiliaryOutputs,
        canvas_wgpu::scene::{alpha_coverage, split_light, surface_outputs::shader, wind},
        production::SpecularAaMode,
    };
    fn validate(src: &str) {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(src)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(src)));
    }
    validate(include_str!("../replay/compact.wgsl"));
    let outputs = CanvasAuxiliaryOutputs {
        normal_roughness: true,
        motion_vectors: true,
        object_id: true,
        ..Default::default()
    };
    let q = SpecularAaMode::GeometricAndTexture;
    let raw = shader::source_for_quality_layout(true, true, true, outputs, true, q);
    let src = split_light::visible_producer(
        split_light::compose(wind::shader::compose(raw), q, true),
        true,
        true,
    );
    let raw = super::coverage::append(src);
    for (count, spans) in [(false, false), (true, false), (false, true), (true, true)] {
        let src = link(
            split_light::move_lights(alpha_coverage::source::compose(&raw, count)),
            count,
            spans,
        );
        validate(&src);
        assert!(src.contains("surface_vertex(input, draw, source_token(input, draw))"));
        let winner = src.split_once("fn fs_wind_winner(").unwrap().1;
        let (before, after) = winner.split_once("if any(winner !=").unwrap();
        assert!(before.contains("dpdx(input.uv)") && !before.contains("load_material(input)"));
        assert!(after.contains("load_material(input)"));
    }
}
