//! 同一组真实风动顶点、面积覆盖和反向深度，记录本视图的实例行与图元序号。
//! 第二遍仍由硬件插值和计算原三角形导数。未命中者在第一次材质读取前退出。
const ENTRY: &str =
    "@fragment fn fs_surface(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool)";
const DEPTH: &str = "@fragment fn fs_wind_depth(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool) -> SurfaceValues";
const KEY: &str = "@builtin(primitive_index) triangle: u32";
const GATE: &str = r#"    let winner = textureLoad(wind_ids, vec2<i32>(vertex.position.xy), 0).xy;
    if any(winner != vec2<u32>(vertex.source_motion_draw.z, triangle)) { discard; }
"#;

/// 仅用于内建风动、单采样、含运动的完整表面程序。必须在覆盖与光照链接后调用。
pub(super) fn link(source: String, filter: bool, count: bool) -> String {
    // 读实际的 draw，不读业务对象 ID。可见列表中的 instance_slot 是紧凑序号。
    // front_facing 和 primitive_index 各占一个片元输入额度。15 个额度只可用 13 列。
    // 来源、运动有效标志和绘制行都是整图元常量，使用同一 flat 向量的三个独立 u32。
    let mut src = source
        .replace(
            "@location(8) @interpolate(flat) source_id: u32,",
            "@location(8) @interpolate(flat) source_motion_draw: vec3<u32>,",
        )
        .replace("@location(11) @interpolate(flat) motion_valid: u32,", "")
        .replace(
            "@location(13) @interpolate(flat) coverage_seed:",
            "@location(11) @interpolate(flat) coverage_seed:",
        )
        .replace("vertex.source_id", "vertex.source_motion_draw.x")
        .replace("vertex.motion_valid", "vertex.source_motion_draw.y")
        .replace(
            "token, motion.previous_clip, main.position, motion.valid",
            "vec3<u32>(token, motion.valid, draw+1u), motion.previous_clip, main.position",
        )
        .replace(
            "vec2<u32>(0u), 0u, vec4<f32>(0.0), vec4<f32>(0.0), 0u",
            "vec2<u32>(0u), vec3<u32>(0u), vec4<f32>(0.0), vec4<f32>(0.0)",
        );
    assert!(src.contains("vec3<u32>(token, motion.valid, draw+1u)"));
    let id_entry = format!(
        "@fragment fn fs_wind_depth(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool, {KEY}) -> @location(0) vec2<u32>"
    );
    assert!(src.contains(DEPTH));
    src = src.replace(DEPTH, &id_entry);
    let (prefix, coverage) = src.split_once(&id_entry).unwrap();
    let coverage = coverage.replacen(
        "return SurfaceValues();",
        "return vec2<u32>(vertex.source_motion_draw.z, triangle);",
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
            format!(
                "    let bucket = 2u * ((u32(vertex.position.x) + u32(vertex.position.y) * 67u) & 4095u);\n    atomicAdd(&gate_count[bucket], 1u);\n{GATE}    atomicAdd(&gate_count[bucket+1u], 1u);\n"
            )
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
                let layout = src
                    .split_once("struct ScreenSurfaceOutput {")
                    .unwrap()
                    .1
                    .split_once('}')
                    .unwrap()
                    .0;
                assert_eq!(
                    layout.matches("@location(").count(),
                    if probability { 13 } else { 11 }
                );
                assert!(
                    layout
                        .contains("@location(8) @interpolate(flat) source_motion_draw: vec3<u32>")
                );
                assert!(src.contains("vertex.source_motion_draw.x"));
                assert!(src.contains("vertex.source_motion_draw.y"));
                assert!(src.contains("vec3<u32>(token, motion.valid, draw+1u)"));
                assert!(!layout.contains("@location(13)"));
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
                    .split_once("return vec2<u32>(vertex.source_motion_draw.z, triangle);")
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
