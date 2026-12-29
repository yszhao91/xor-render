//! 九点核的寻址在当前矩形内可分离。先求两角再组合坐标，保持行序、每点权重及覆盖测试。
pub(super) fn specialize(mut src: String) -> String {
    let start = src.find("fn neighborhood(").unwrap();
    let end = start + src[start..].find("let layered =").unwrap();
    let mut kernel = src[start..end].to_owned();
    let anchor = kernel.find("var mean =").unwrap();
    kernel.insert_str(
        anchor,
        "let low=current_pixel(pixel-vec2i(1));let high=current_pixel(pixel+vec2i(1));\n",
    );
    for (i, x) in ["low.x", "pixel.x", "high.x"].iter().enumerate() {
        for (j, y) in ["low.y", "pixel.y", "high.y"].iter().enumerate() {
            let old = format!(
                "current_pixel(pixel + vec2<i32>({}, {}))",
                i as i32 - 1,
                j as i32 - 1
            );
            assert_eq!(kernel.matches(&old).count(), 1);
            kernel = kernel.replace(&old, &format!("vec2i({x},{y})"));
        }
    }
    src.replace_range(start..end, &kernel);
    // 同一合法位置的三路互不依赖。无论历史颜色能否使用，原深度、身份和反应门都保留。
    let old = "if textureLoad(previous_reactive, tap, 0).r > 0.0 ||\n        textureLoad(previous_id, tap, 0).r != token { return false; }\n    return history_depth_matches(tap, token, predicted_distance);";
    assert_eq!(src.matches(old).count(), 1);
    src.replace(old,"let covered=textureLoad(previous_reactive,tap,0).r>0.0;let same=textureLoad(previous_id,tap,0).r==token;let ok=history_depth_matches(tap,token,predicted_distance);return !covered && same && ok;")
}

#[test]
fn nine_taps_remain_inside_logical_rect() {
    let src = super::footprint::specialize(&super::source(true));
    for code in [
        specialize(super::paired::specialize(&src)),
        specialize(super::paired::schedule(&src, 4)),
    ] {
        let body = code
            .split_once("fn neighborhood(")
            .unwrap()
            .1
            .split_once("let layered =")
            .unwrap()
            .0;
        assert_eq!(body.matches("current_pixel(").count(), 2);
        assert_eq!(body.matches("let tap = vec2i(").count(), 9);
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
