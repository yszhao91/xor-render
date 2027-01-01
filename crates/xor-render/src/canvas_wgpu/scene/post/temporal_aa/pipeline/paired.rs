//! 只替换同帧间接光的取样调度。两个深度请求均先发出，再依原顺序累加贡献。
//! 网格边界外不访问纹理。复用既有辐射、遮挡、权重和历史核，避免两份公式漂移。
pub(super) fn specialize(src: &str) -> String {
    schedule(src, 2)
}

/// 四条射线先同时请求各自的深度，再依次使用原来的可见性与累加核。
/// 仅加载夹到本视图的深度，越界射线仍然不参与任何光照。
pub(super) fn schedule(src: &str, width: usize) -> String {
    let overlap = crate::canvas_wgpu::scene::split_light::scheduled_frame()
        || crate::canvas_wgpu::scene::split_light::kernel::selected().tile;
    scheduled(src, width, overlap)
}

// 前向管线只改变间接光射线的访存调度，保留九点邻域原始循环及其浮点累加顺序。
pub(super) fn forward(src: &str) -> String {
    rays(&src.replace("\r\n", "\n"), 4, true)
}

fn rays(src: &str, width: usize, overlap: bool) -> String {
    assert!(matches!(width, 2 | 4));
    let (head, body) = src
        .split_once("    for (var i = 0; i < 16; i++) {")
        .unwrap();
    let (advance, eval) = body.split_once("        // 禁止边缘重复采样").unwrap();
    let (_, eval) = eval
        .split_once("let source_depth = textureLoad(current_depth, q, 0).x;")
        .unwrap();
    let (sample, tail) = eval.split_once("\n    }\n    // 前向路径").unwrap();
    let mut shader = head.to_owned();
    shader.push_str(&format!("    for (var i = 0; i < 16; i += {width}) {{\n"));
    for lane in 0..width {
        shader.push_str(
            &advance
                .replace("let q =", &format!("let q{lane} ="))
                .replace("let step_px =", &format!("let step_px{lane} ="))
                .replace("ray * step_px", &format!("ray * step_px{lane}"))
                .replace("f32(i)", &format!("f32(i + {lane})")),
        );
        if width == 4 {
            shader.push_str(&format!(
                "
        let pixel{lane}=current_pixel(q{lane});
        let valid{lane}=all(pixel{lane}==q{lane});
        let z{lane}=textureLoad(current_depth,pixel{lane},0).x;
"
            ));
            continue;
        }
        shader.push_str(&format!(
            "
        let valid{lane} = all(current_pixel(q{lane}) == q{lane});
        var z{lane} = 0.0;
        if valid{lane} {{ z{lane} = textureLoad(current_depth, q{lane}, 0).x; }}
"
        ));
    }
    // 每条射线在自己的单次循环中提前结束，不得连带跳掉另一条。
    let mut sample = sample.replace("continue;", "break;");
    if overlap {
        // 端点通过距离与方向门后，法线和遮罩不互相依赖，避免短路产生串行访存。
        sample = sample.replace(
            "if dot(m, m) < 0.25 || textureLoad(reactive_mask, q, 0).x > 0.0",
            "let covered=textureLoad(reactive_mask, q, 0).x; if dot(m, m) < 0.25 || covered > 0.0",
        );
    }
    for lane in 0..width {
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
    shader.push_str(tail);
    shader
}

// 已展开邻域的分离光照另行复用中心深度、颜色和反应遮罩。
fn scheduled(src: &str, width: usize, overlap: bool) -> String {
    let shader = rays(src, width, overlap)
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
    let (before, center) = shader.split_once("let raw = center_rgb;").unwrap();
    let center = center
        .replacen("textureLoad(reactive_mask, tap, 0).r", "0.0", 1)
        .replacen("textureLoad(current_depth, tap, 0).r", "center_z", 1)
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
        );
    format!("{before}let raw = center_rgb;{center}")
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

#[test]
fn four_rays_keep_all_sixteen_and_clip_each_request() {
    let src = super::footprint::specialize(&super::source(true));
    check_four_rays(&schedule(&src, 4));
}

#[test]
fn forward_keeps_the_original_neighborhood_and_all_rays() {
    let raw = super::source(true).replace("\r\n", "\n");
    let code = forward(&raw);
    // 预取不得改变时域邻域内的浮点累加顺序。
    fn neighborhood(src: &str) -> &str {
        let (_, body) = src.split_once("fn neighborhood(").unwrap();
        body.split_once("\n}").unwrap().0
    }
    assert!(neighborhood(&raw).contains("for (var x = -1; x <= 1; x++) {"));
    assert_eq!(neighborhood(&raw), neighborhood(&code));
    check_four_rays(&code);
}

#[cfg(test)]
fn check_four_rays(code: &str) {
    assert!(code.contains("i < 16; i += 4"));
    assert_eq!(
        code.matches("let visibility = bounce_visibility(").count(),
        4
    );
    for lane in 0..4 {
        assert!(code.contains(&format!("let pixel{lane}=current_pixel(q{lane});")));
        assert!(code.contains(&format!("if valid{lane} {{")));
    }
    assert!(
        code.find("textureLoad(current_depth,pixel3").unwrap()
            < code.find("let delta = bounce_world(q").unwrap()
    );
    let module = wgpu::naga::front::wgsl::parse_str(code)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(code)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn independent_mask_requests_keep_geometry_gates() {
    let src = super::footprint::specialize(&super::source(true));
    let scheduled = scheduled(&src, 2, true);
    assert_eq!(scheduled.matches("let covered=textureLoad").count(), 2);
    let module = wgpu::naga::front::wgsl::parse_str(&scheduled).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}
