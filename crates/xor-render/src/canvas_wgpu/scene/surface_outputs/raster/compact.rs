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
