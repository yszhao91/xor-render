//! 仅内建不透明植被的纯材质入口。已由当前实例参数表、光表和绘制域证明不需前向回退。
//! 与通用入口共享导数、风、覆盖、运动、天气及四附件代码，不把光照循环带到热路径。
pub(super) fn link(mut source: String) -> String {
    let (_, body) = source.split_once("@fragment fn fs_surface(").unwrap();
    let (prefix, condition) = body
        .split_once("if !optics.enabled && all(emissive==")
        .unwrap();
    let (_, branch) = condition.split_once("scene.light_counts.y==0u {").unwrap();
    let (material, _) = branch
        .split_once("var lit = indirect_environment(")
        .unwrap();
    // 原分支末尾含闭合括号，对应这里的片元函数体。
    assert!(material.trim_end().ends_with('}'));
    let compact = format!("\n@fragment fn fs_wind_material({prefix}{material}\n");
    source.push_str(&compact);
    source
}

// 仅用于已由 compact::eligible 证明为不透明、受光且无自发光的整段。
// 保留槽位检查和采样 alpha，后者仍供薄片透光使用。未通过的批次沿用 fs_surface。
pub(super) fn specialize(source: &mut String) {
    let Some(start) = source.find("@fragment fn fs_wind_material(") else {
        return;
    };
    let mut body = source.split_off(start);
    for (first, last) in [
        // 面积覆盖链接器会改写透明度函数名，以两种入口共享的局部量为边界。
        ("let coverage = ", "let reads = material_reads();"),
        ("var sampled_emissive =", "let view = view_direction("),
        ("let emissive = material.emissive.", "if debug_view_mode()"),
        ("if material.flags.x>0.5 {", "let authored_base ="),
    ] {
        let begin = body
            .find(first)
            .unwrap_or_else(|| panic!("缺少内建材质起点 {first}"));
        let end = begin
            + body[begin..]
                .find(last)
                .unwrap_or_else(|| panic!("缺少内建材质终点 {last}"));
        body.replace_range(begin..end, "");
    }
    // 已认证全不透明。独立 AO 可以和基色、ORM 一起先发请求，不等法线、阴影和天气。
    // ORM 共图仍取原 sampled_pbr.r，所有梯度、薄片 alpha 和材质槽验证保留。
    let first = body.find("var sampled_occlusion =").unwrap();
    let end = first + body[first..].find("let view = view_direction(").unwrap();
    let fetch = body.drain(first..end).collect::<String>();
    let normals = body
        .find("let normal_surface =")
        .or_else(|| body.find("var normal = surface_normal("))
        .unwrap();
    body.insert_str(normals, &fetch);
    source.push_str(&body);
}

#[cfg(test)]
mod tests {
    #[test]
    fn wind_material_has_no_forward_lighting_but_preserves_coverage_and_history() {
        use crate::canvas_wgpu::scene::{split_light, surface_outputs::shader, wind};
        let outputs = crate::canvas::CanvasAuxiliaryOutputs {
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
            ..Default::default()
        };
        let quality = crate::production::SpecularAaMode::GeometricAndTexture;
        for late in [false, true] {
            for probability in [false, true] {
                let raw =
                    shader::source_for_quality_layout(true, true, true, outputs, true, quality);
                let raw = split_light::compose(wind::shader::compose(raw), quality, true);
                let raw = split_light::visible_producer(raw, true, late);
                let src = super::link(split_light::move_lights(
                    crate::canvas_wgpu::scene::alpha_coverage::source::compose(&raw, probability),
                ));
                let module = wgpu::naga::front::wgsl::parse_str(&src)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::all(),
                )
                .validate(&module)
                .unwrap();
                let body = src.split_once("fn fs_wind_material(").unwrap().1;
                for symbol in [
                    "weather_deposition(",
                    if probability {
                        "apply_material_coverage("
                    } else {
                        "apply_alpha_mask("
                    },
                    "result.object_id",
                    "result.surface_response",
                    "result.motion",
                ] {
                    assert!(body.contains(symbol), "{symbol}");
                }
                assert!(!body.contains("indirect_environment("));
                assert!(!body.contains("evaluate_light("));
            }
        }
    }
}
