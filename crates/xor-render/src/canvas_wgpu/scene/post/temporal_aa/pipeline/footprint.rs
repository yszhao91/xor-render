//! 在建管线时固定九个偏移，消除动态向量索引，中心复用本次直接光。逐行累加顺序不变。
pub(super) fn specialize(src: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let (header, kernel) = src.split_once("fn neighborhood(pixel: vec2<i32>)").unwrap();
    let (setup, taps) = kernel
        .split_once(
            "    for (var y = -1; y <= 1; y++) {\n        for (var x = -1; x <= 1; x++) {\n",
        )
        .unwrap();
    let (tap, tail) = taps.split_once("\n        }\n    }\n").unwrap();
    let mut body =
        format!("{header}fn neighborhood(pixel: vec2<i32>, center_rgb: vec3<f32>){setup}");
    for y in -1..=1 {
        for x in -1..=1 {
            let mut code = tap
                .replace("vec2<i32>(x, y)", &format!("vec2<i32>({x}, {y})"))
                .replace("[x+1]", &format!("[{}]", x + 1))
                .replace("[y+1]", &format!("[{}]", y + 1));
            if x == 0 && y == 0 {
                code = code
                    .replace("textureLoad(current_color, tap, 0).rgb", "center_rgb")
                    .replace("textureLoad(current_id, tap, 0).r", "center");
            }
            body.push_str("{\n");
            body.push_str(&code);
            body.push_str("\n}\n");
        }
    }
    body.push_str(&tail.replace(
        "let neighbors = neighborhood(pixel);",
        "let neighbors = neighborhood(pixel, direct.rgb);",
    ));
    body
}

#[cfg(test)]
mod tests {
    #[test]
    fn coverage_reads_only_the_validated_history_texel() {
        // 非二次幂宽度用倒数乘法往返时，误差恰好落在对齐阈值之外。
        let width = 8284.0_f32;
        let x = 8215.0_f32;
        let uv = (x + 0.5) * width.recip();
        assert_eq!((uv * width - 0.5) - x, 1.0 / 1024.0);
        let raw = super::super::source(true);
        for code in [
            super::super::source(false),
            super::super::paired::forward(&raw),
            raw,
        ] {
            let section = code.split_once("fn coverage_history(").unwrap().1;
            let (check, rest) = section.split_once("fn paired_coverage(").unwrap();
            assert!(check.contains("let tap = coverage_tap(pixel);"));
            assert_eq!(check.matches("textureLoad(previous_depth").count(), 1);
            assert!(!check.contains("valid_history_pixel("));
            assert!(rest.contains("textureLoad(previous_color,coverage_tap(pixel),0)"));
        }
    }

    #[test]
    fn fixed_taps_keep_kernel_order_bounds_and_history_checks() {
        for ssil in [false, true] {
            let code = super::specialize(&super::super::source(ssil));
            let kernel = code
                .split_once("fn neighborhood(")
                .unwrap()
                .1
                .split_once("let layered =")
                .unwrap()
                .0;
            assert_eq!(
                kernel.matches("textureLoad(current_color, tap, 0)").count(),
                8
            );
            assert_eq!(kernel.matches("let raw = center_rgb;").count(), 1);
            assert_eq!(kernel.matches("coverage +=").count(), 9);
            assert_eq!(kernel.matches("rejected +=").count(), 9);
            assert_eq!(
                kernel.matches("textureLoad(current_depth, tap, 0)").count(),
                9
            );
            let mut remaining = kernel;
            for y in -1..=1 {
                for x in -1..=1 {
                    remaining = remaining
                        .split_once(&format!("current_pixel(pixel + vec2<i32>({x}, {y}))"))
                        .unwrap()
                        .1;
                }
            }
            let taps = code
                .split_once("fn history_taps_valid(")
                .unwrap()
                .1
                .split_once("fn coverage_history(")
                .unwrap()
                .0;
            assert_eq!(taps.matches("valid_history_pixel(").count(), 4);
            assert_eq!(taps.matches("fraction.x != 0.0").count(), 2);
            assert_eq!(taps.matches("fraction.y != 0.0").count(), 1);
            let pair = code
                .split_once("fn paired_coverage(")
                .unwrap()
                .1
                .split_once("fn history_color(")
                .unwrap()
                .0;
            assert_eq!(pair.matches("textureLoad(previous_id,").count(), 1);
            assert!(pair.contains("history_depth_matches(") && pair.contains("previous_reactive"));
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
}
