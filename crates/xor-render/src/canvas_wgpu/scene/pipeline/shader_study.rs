//! 单独的开发版 GPU 对照实验。必须显式同时请求计时和实验，不能将中途画面作为成品。
//! 原始时间戳的帧号从 1 开始。每十帧一个区间，正反各跑一次，用完整段检查漂移。
use std::sync::OnceLock;

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let active = std::env::var_os("XOR_RENDER_SHADER_STUDY").is_some_and(|v| v == "paired-v1")
            && std::env::var_os("XOR_GPU_FRAME_TIMING").is_some_and(|v| v == "1");
        if active {
            eprintln!("[ShaderStudy] paired-v1 frames=400 diagnostic_only=true");
        }
        active
    })
}

fn phase(completed: u64) -> u8 {
    let i = (completed / 10) % 40;
    (if i < 20 { i } else { 39 - i }) as u8 % 19
}

pub(in crate::canvas_wgpu::scene) fn marker(completed: u64) -> f32 {
    if enabled() {
        f32::from(phase(completed))
    } else {
        0.0
    }
}

/// 仅修改宿主生成的 WGSL，作者原文与工程资产不变。开发版普通运行不引入额外着色分支。
pub(super) fn instrument(source: String) -> String {
    if !enabled() || !source.contains("fn fs_scene(") || source.contains("fn xor_study(") {
        return source;
    }
    compose(source)
}

fn enter(code: &mut String, name: &str, guard: &str) {
    let Some(pos) = code.find(&format!("fn {name}(")) else {
        return;
    };
    if let Some(start) = code[pos..].find('{') {
        code.insert_str(pos + start + 1, guard);
    }
}

fn compose(mut code: String) -> String {
    code.push_str("\nfn xor_study(i:u32)->bool {return scene.atmosphere_padding==f32(i);}\n");
    // 只替换实际存在的高度组。使用有限的中性参数，避免零法线传播到后续光照。
    for mask in [13, 14, 15] {
        let mut neutral = format!("if xor_study(1u) {{var neutral:AgTerrainGroup{mask};");
        if mask & 1 != 0 {
            neutral.push_str("neutral.s0=vec3<f32>(0.5);");
        }
        if mask & 2 != 0 {
            neutral.push_str("neutral.s1=vec3<f32>(0.0,1.0,0.0);");
        }
        neutral.push_str("neutral.s2=vec4<f32>(1.0,0.7,0.0,0.5);return neutral;}");
        enter(&mut code, &format!("ag_height_{mask}"), &neutral);
    }
    // 两个消费者保留实际蒙版与几何深度。法线等派生输出会变化，不能相加推算整帧。
    let family = if code.contains("fn wind_current_frame(") {
        2
    } else {
        3
    };
    // 两个几何负控只在当前视图裁剪，保持 CPU 提交及阴影集。露出的背景会改变成本。
    for (applies, id) in [(family == 2, 15), (code.contains("fn ag_height_"), 16)] {
        if applies {
            code = code.replacen(
                "if instance.valid == 0u || !main_visible(",
                &format!("if xor_study({id}u) || instance.valid == 0u || !main_visible("),
                1,
            );
        }
    }
    for (start, value) in [
        ("fn fs_scene(", "vec4<f32>(1.0)"),
        ("fn fs_surface(", "SurfaceValues()"),
    ] {
        let Some((prefix, tail)) = code.split_once(start) else {
            continue;
        };
        let offset = prefix.len() + start.len();
        let Some((body, _)) = tail.split_once("\n}") else {
            continue;
        };
        if value == "SurfaceValues()" && !body.contains("-> SurfaceValues") {
            continue;
        }
        if let Some(pos) = body.find("let reads = material_reads();") {
            code.insert_str(offset+pos, &format!("if xor_study(17u) || xor_study({family}u) || (xor_study(14u) && material.flags.w>=0.0) {{return {value};}}\n    "));
        }
    }
    // 只跳过直接和间接照明，基色、法线和天气仍按实际下游使用情况执行。
    code = code.replace(
        "var lit = indirect_environment(",
        "if xor_study(18u) {return vec4<f32>(base,alpha);}var lit = indirect_environment(",
    );
    code = code.replace("let deposit=lit &&", "let deposit=!xor_study(4u) && lit &&");
    enter(
        &mut code,
        "weather_ripple",
        "if xor_study(5u) {return original;}",
    );
    code = code.replace(
        "if (input.interaction_lighting.y & scene.directional_direction.mask)",
        "if !xor_study(6u) && (input.interaction_lighting.y & scene.directional_direction.mask)",
    );
    enter(
        &mut code,
        "indirect_environment",
        "if xor_study(7u) {return vec3<f32>(0.0);}",
    );
    for name in ["sun_grid_direct", "cloud_shadow_visibility"] {
        enter(&mut code, name, "if xor_study(8u) {return 1.0;}");
    }
    code = code.replace(
        "let probe=weather_transfer(weather_receiver);",
        "if xor_study(9u) {return fallback;}let probe=weather_transfer(weather_receiver);",
    );
    enter(
        &mut code,
        "shadow_visibility",
        "if xor_study(10u) {return 1.0;}",
    );
    enter(
        &mut code,
        "surface_texture_normal_variance",
        "if xor_study(11u) {return 0.0;}",
    );
    enter(
        &mut code,
        "weather_shelter_exposure",
        "if xor_study(12u) {return vec2<f32>(1.0);}",
    );
    enter(
        &mut code,
        "ag_terrain_meso",
        "if xor_study(13u) {return fine;}",
    );
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_is_symmetric_and_starts_and_ends_in_reference() {
        for i in 0..400 {
            assert_eq!(phase(i), phase(399 - i));
            assert_eq!(phase(i), phase(i + 400));
        }
        let stages: Vec<_> = (0..20).map(|n| phase(10 * n)).collect();
        assert_eq!(
            stages,
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 0]
        );
    }

    #[test]
    fn probes_are_in_the_real_entry_points() {
        let source = compose(
            super::super::source::shader_source_with_material_statistics(true, true, true, true),
        );
        for id in [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 17, 18] {
            assert!(source.contains(&format!("xor_study({id}u)")), "缺实验 {id}");
        }
        validate(&source);
        let base =
            super::super::source::shader_source_with_material_statistics(true, true, true, false);
        let windy = compose(crate::canvas_wgpu::scene::wind::shader::compose(base));
        assert!(windy.contains("xor_study(15u)") && windy.contains("xor_study(2u)"));
        assert!(!windy.contains("xor_study(3u)"));
        validate(&windy);
    }

    fn validate(source: &str) {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    }
}
