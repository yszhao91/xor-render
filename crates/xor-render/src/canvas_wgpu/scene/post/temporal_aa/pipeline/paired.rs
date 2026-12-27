//! 只替换同帧间接光的取样调度。两个深度请求均先发出，再依原顺序累加贡献。
//! 网格边界外不访问纹理。复用既有辐射、遮挡、权重和历史核，避免两份公式漂移。
pub(super) fn specialize(src: &str) -> String {
    let (head, body) = src
        .split_once("    for (var i = 0; i < 16; i++) {")
        .unwrap();
    let (advance, eval) = body.split_once("        // 禁止边缘重复采样").unwrap();
    let (_, eval) = eval
        .split_once("let source_depth = textureLoad(current_depth, q, 0).x;")
        .unwrap();
    let (sample, tail) = eval.split_once("\n    }\n    // 前向路径").unwrap();
    let mut shader = head
        .replace(
            "fn neighborhood(pixel: vec2<i32>, center_rgb: vec3<f32>)",
            "fn neighborhood(pixel: vec2<i32>, center_rgb: vec3<f32>, center_z: f32)",
        )
        .replace(
            "fn bounce(pixel: vec2<i32>, direct: vec3<f32>)",
            "fn bounce(pixel: vec2<i32>, direct: vec3<f32>, depth: f32)",
        )
        .replace("|| textureLoad(reactive_mask, pixel, 0).x > 0.0", "")
        .replace("let depth = textureLoad(current_depth, pixel, 0).x;", "");
    // 仅中心有 current_id 与直接光的已有别名。邻点仍逐个重建，不能将边缘 clamp 当中心。
    let (before, center) = shader.split_once("let raw = center_rgb;").unwrap();
    let center = center
        .replacen("textureLoad(reactive_mask, tap, 0).r", "0.0", 1)
        .replacen("textureLoad(current_depth, tap, 0).r", "center_z", 1);
    shader = format!("{before}let raw = center_rgb;{center}");
    shader.push_str("    for (var i = 0; i < 16; i += 2) {\n");
    for lane in 0..2 {
        shader.push_str(
            &advance
                .replace("let q =", &format!("let q{lane} ="))
                .replace("let step_px =", &format!("let step_px{lane} ="))
                .replace("ray * step_px", &format!("ray * step_px{lane}"))
                .replace("f32(i)", &format!("f32(i + {lane})")),
        );
        shader.push_str(&format!(
            "
        let valid{lane} = all(current_pixel(q{lane}) == q{lane});
        var z{lane} = 0.0;
        if valid{lane} {{ z{lane} = textureLoad(current_depth, q{lane}, 0).x; }}
"
        ));
    }
    // 每条射线在自己的单次循环中提前结束，不得连带跳掉另一条。
    let sample = sample.replace("continue;", "break;");
    for lane in 0..2 {
        shader.push_str(&format!(
            "
        if valid{lane} {{
            let q = q{lane};
            let source_depth = z{lane};
            loop {{ {sample}
                break;
            }}
        }}
"
        ));
    }
    shader.push_str("\n    }\n    // 前向路径");
    shader.push_str(
        &tail
            .replace(
                "let indirect = bounce(pixel, direct.rgb);",
                "
    if textureLoad(reactive_mask, pixel, 0).x > 0.0 { return direct; }
    let center_z = textureLoad(current_depth, pixel, 0).x;
    let indirect = bounce(pixel, direct.rgb, center_z);",
            )
            .replace(
                "neighborhood(pixel, direct.rgb);",
                "neighborhood(pixel, direct.rgb, center_z);",
            ),
    );
    shader
}

#[cfg(test)]
mod tests {
    #[test]
    fn paired_keeps_sixteen_rays_and_does_not_reread_center() {
        let raw = super::super::source(true);
        let code = super::specialize(&super::super::footprint::specialize(&raw));
        assert_eq!(
            code.matches("textureLoad(current_depth, tap, 0)").count(),
            8
        );
        assert_eq!(
            code.matches("textureLoad(reactive_mask, tap, 0)").count(),
            8
        );
        assert_eq!(
            code.matches("textureLoad(current_depth, pixel, 0)").count(),
            1
        );
        assert_eq!(
            code.matches("textureLoad(reactive_mask, pixel, 0)").count(),
            1
        );
        assert!(code.contains("i < 16; i += 2"));
        assert_eq!(
            code.matches("let visibility = bounce_visibility(").count(),
            2
        );
        assert!(
            code.find("textureLoad(current_depth, q1").unwrap()
                < code.find("let delta = bounce_world(q").unwrap()
        );
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
