//! 仅限显式请求通道内时间戳的开发离屏设备。代理图像不可交付。
//! 覆盖、实例号、运动及上一帧深度仍走实际入口。四个光照槽始终保留原格式。
fn mode(device: &wgpu::Device) -> Option<String> {
    if !device
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES)
    {
        return None;
    }
    std::env::var("XOR_RENDER_SURFACE_COST").ok()
}
pub(super) fn masked(device: &wgpu::Device) -> bool {
    mode(device).as_deref() == Some("masked")
}
pub(super) fn link(device: &wgpu::Device, mut source: String) -> String {
    let study = mode(device);
    if let Some(mode) = study.as_deref() {
        super::terrain::observe(&mut source, mode);
    }
    if study.as_deref() == Some("specialized")
        && !crate::canvas_wgpu::scene::split_light::specialized_wind()
    {
        super::compact::specialize(&mut source);
    }
    if matches!(study.as_deref(), Some("payload" | "masked"))
        && source.contains("result.surface_response=")
    {
        proxy(&mut source, "fs_surface");
        proxy(&mut source, "fs_wind_material");
    }
    source
}

fn proxy(source: &mut String, name: &str) {
    let Some(start) = source.find(&format!("@fragment fn {name}(")) else {
        return;
    };
    let body = &source[start..];
    let mut level = 0;
    let end = body
        .char_indices()
        .find_map(|(i, c)| {
            match c {
                '{' => level += 1,
                '}' => {
                    level -= 1;
                    if level == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
            None
        })
        .expect("表面入口应有结束括号");
    let body = &body[..end];
    let cut = body
        .find("let reads = material_reads();")
        .expect("缺少材质覆盖边界");
    assert!(
        body[..cut].contains("apply_alpha_mask(")
            || body[..cut].contains("apply_material_coverage(")
    );
    // 复制真实 AOV 写入语句，保留各 PSO 的可选槽定义。代理使用非常量，避免常量填色。
    let mut tail = String::from("var result:SurfaceValues;\n");
    for field in ["object_id", "motion_vectors", "predicted_previous_depth"] {
        if let Some(offset) = body.find(&format!("result.{field} =")) {
            let line = body[offset..].split_once(';').unwrap().0;
            tail.push_str(line);
            tail.push_str(";\n");
        }
    }
    tail.push_str(
        r#"
    result.normal_roughness=vec4<f32>(input.normal,sampled.g);
    result.fixed_light=vec4<f32>(input.world_position,input.position.z);
    result.ambient_light=vec4<f32>(input.normal,sampled.r);
    result.surface_color=sampled;
    result.surface_response=vec4<f32>(input.uv.xy,sampled.b,input.color.a);
    return result;
"#,
    );
    source.replace_range(start + cut..start + end, &tail);
}

#[test]
fn proxy_keeps_coverage_motion_and_all_four_exports() {
    use crate::canvas_wgpu::scene::{alpha_coverage, split_light, surface_outputs::shader, wind};
    let outputs = crate::canvas::CanvasAuxiliaryOutputs {
        normal_roughness: true,
        motion_vectors: true,
        object_id: true,
        ..Default::default()
    };
    let quality = crate::production::SpecularAaMode::GeometricAndTexture;
    for probability in [false, true] {
        let raw = shader::source_for_quality_layout(true, true, true, outputs, true, quality);
        let raw = split_light::visible_producer(
            split_light::compose(wind::shader::compose(raw), quality, true),
            true,
            false,
        );
        let mut src = super::compact::link(split_light::move_lights(
            alpha_coverage::source::compose(&raw, probability),
        ));
        let mut specialized = src.clone();
        super::compact::specialize(&mut specialized);
        let fragment = specialized.split_once("fn fs_wind_material(").unwrap().1;
        assert!(
            !fragment.contains("apply_alpha_mask(")
                && !fragment.contains("apply_material_coverage(")
        );
        assert!(fragment.contains("sampled.a") && fragment.contains("weather_deposition("));
        let module = wgpu::naga::front::wgsl::parse_str(&specialized)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&specialized)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        for entry in ["fs_surface", "fs_wind_material"] {
            proxy(&mut src, entry)
        }
        let module = wgpu::naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        for entry in ["fs_surface", "fs_wind_material"] {
            let part = src
                .split_once(&format!("fn {entry}("))
                .unwrap()
                .1
                .split_once("return result;")
                .unwrap()
                .0;
            for k in [
                "result.object_id",
                "result.motion_vectors",
                "result.predicted_previous_depth",
                "result.fixed_light",
                "result.ambient_light",
                "result.surface_color",
                "result.surface_response",
            ] {
                assert!(part.contains(k))
            }
            assert!(!part.contains("weather_deposition("));
        }
    }
}
