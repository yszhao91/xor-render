//! 同一组真实风动顶点、面积覆盖和反向深度，记录本视图的实例行与图元序号。
//! 第二遍仍由硬件插值和计算原三角形导数。未命中者在第一次材质读取前退出。
const ENTRY: &str =
    "@fragment fn fs_surface(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool)";
const DEPTH: &str = "@fragment fn fs_wind_depth(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool) -> SurfaceValues";
const KEY: &str = "@builtin(primitive_index) triangle: u32";
const GATE: &str = r#"    let winner = textureLoad(wind_ids, vec2<i32>(vertex.position.xy), 0).xy;
    if any(winner != vec2<u32>(vertex.wind_draw, triangle)) { discard; }
"#;

/// 仅用于内建风动、单采样、含运动的完整表面程序。必须在覆盖与光照链接后调用。
pub(super) fn link(source: String, filter: bool, count: bool) -> String {
    // 读实际的 draw，不读业务对象 ID。可见列表中的 instance_slot 是紧凑序号。
    let mut src = source
        .replace(
            "struct ScreenSurfaceOutput {",
            "struct ScreenSurfaceOutput {\n    @location(14) @interpolate(flat) wind_draw: u32,",
        )
        .replace(
            "return ScreenSurfaceOutput(vec4<f32>(2.0,",
            "return ScreenSurfaceOutput(0u, vec4<f32>(2.0,",
        )
        .replace(
            "return ScreenSurfaceOutput(main.position,",
            "return ScreenSurfaceOutput(draw+1u, main.position,",
        );
    assert!(src.contains("return ScreenSurfaceOutput(draw+1u,"));
    let id_entry = format!("@fragment fn fs_wind_depth(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool, {KEY}) -> @location(0) vec2<u32>");
    assert!(src.contains(DEPTH));
    src = src.replace(DEPTH, &id_entry);
    let (prefix, coverage) = src.split_once(&id_entry).unwrap();
    let coverage = coverage.replacen(
        "return SurfaceValues();",
        "return vec2<u32>(vertex.wind_draw, triangle);",
        1,
    );
    let mut linked = format!("enable primitive_index;\n{prefix}{id_entry}{coverage}");
    if filter {
        // 保留原入口给非实验批次。胜者复用完全相同的 PBR、概率遮罩、导数和运动向量。
        let (_, body) = prefix.split_once(ENTRY).expect("完整风动表面入口");
        // 内建入口在多处提前返回。以函数的成对括号为界，避免依赖末尾换行格式。
        let mut level = 0;
        let end = body
            .match_indices(['{', '}'])
            .find_map(|(at, token)| {
                level += if token == "{" { 1 } else { -1 };
                (level == 0).then_some(at)
            })
            .expect("表面函数闭合");
        let body = &body[..end];
        let read = "    let material = load_material(input);";
        let (gradients, rest) = body.split_once(read).expect("首个材质读取");
        let gate = if count {
            linked.push_str("\n@group(2) @binding(14) var<storage,read_write> gate_count: array<atomic<u32>>;\n");
            format!("    let bucket = 2u * ((u32(vertex.position.x) + u32(vertex.position.y) * 67u) & 4095u);\n    atomicAdd(&gate_count[bucket], 1u);\n{GATE}    atomicAdd(&gate_count[bucket+1u], 1u);\n")
        } else {
            GATE.to_owned()
        };
        linked.push_str(&format!("\n@group(2) @binding(13) var wind_ids: texture_2d<u32>;\n@fragment fn fs_wind_winner(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool, {KEY}){gradients}{gate}{read}{rest}\n}}\n"));
    }
    linked
}

#[cfg(test)]
mod tests {
    use crate::{
        canvas::CanvasAuxiliaryOutputs,
        canvas_wgpu::scene::{alpha_coverage, split_light, surface_outputs::shader, wind},
        production::SpecularAaMode,
    };

    #[test]
    fn wind_identity_keeps_original_alpha_and_rejects_before_heavy_work() {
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
        );
        let raw = super::super::coverage::append(src);
        for probability in [false, true] {
            let ready =
                split_light::move_lights(alpha_coverage::source::compose(&raw, probability));
            for (filter, count) in [(false, false), (true, false), (true, true)] {
                let src = super::link(ready.clone(), filter, count);
                assert_eq!(count, src.contains("atomicAdd(&gate_count"));
                let module = wgpu::naga::front::wgsl::parse_str(&src)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::all(),
                )
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
                let depth = src
                    .split_once("fn fs_wind_depth(")
                    .unwrap()
                    .1
                    .split_once("return vec2<u32>(vertex.wind_draw, triangle);")
                    .unwrap()
                    .0;
                assert!(depth.contains(if probability {
                    "apply_material_coverage("
                } else {
                    "apply_alpha_mask("
                }));
                assert!(!depth.contains("weather_deposition("));
                assert_eq!(filter, src.contains("fn fs_wind_winner("));
                if filter {
                    let win = src.split_once("fn fs_wind_winner(").unwrap().1;
                    let (pre, post) = win.split_once("if any(winner !=").unwrap();
                    assert!(pre.contains("dpdx(input.uv)") && !pre.contains("textureSampleGrad("));
                    assert!(
                        post.contains("load_material(input)")
                            && post.contains("weather_deposition(")
                    );
                    assert!(!post.contains("dpdx("));
                }
            }
        }
    }
}
