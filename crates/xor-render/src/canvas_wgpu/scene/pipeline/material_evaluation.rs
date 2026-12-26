//! 主表面和法线输出的共同求值链。只在管线组装时决定消费域，片元不增加动态模式判断。
//! 作者表达式仍由原链接器在各自入口绑定，场景深度、透射、覆盖和梯度合同沿用原实现。
const MAIN_ENTRY: &str = r#"// 附加层有独立受光域，构建相应光学族时打开。常量不占材质 ABI。
const INDEPENDENT_LIGHT_LOBES = false;
@fragment
fn fs_scene(input: SceneOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
"#;
const RETAIN_OPAQUE: &str = "    if material.transmission.w>0.5 {discard;}\n";
const COVERAGE_AND_PBR: &str = r#"    let coverage = material_mask_opacity(material, sampled, input.color.a);
    apply_alpha_mask(material, coverage);
    let reads = material_reads();
    var sampled_pbr = vec4<f32>(1.0);
    if (reads & 1u) != 0u {
        sampled_pbr = textureSampleGrad(metallic_roughness_texture, metallic_roughness_sampler, slot_uv(input.uv, 2u),
            slot_gradient(uv_dx, 2u) * material_sampling.scale_23.xy, slot_gradient(uv_dy, 2u) * material_sampling.scale_23.xy);
    }
"#;
const BASE_NORMAL: &str = r#"    var normal = surface_normal(input, material, front, slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u), world_dx, world_dy);
"#;

/// 独立光学层的方向支撑域不受底层法线限制。重复叠加多个层时保持开启。
pub(super) fn independent_lobes(source: &mut String) {
    const DISABLED: &str = "const INDEPENDENT_LIGHT_LOBES = false;";
    const ENABLED: &str = "const INDEPENDENT_LIGHT_LOBES = true;";
    if let Some(index) = source.find(DISABLED) {
        source.replace_range(index..index + DISABLED.len(), ENABLED);
    }
    assert!(source.contains(ENABLED));
}

/// 主图过滤推迟的透射行，表面仍记录前层法线。使用显式梯度的材料读取可在裁剪后执行。
fn evaluate(out: &mut String, statistics: bool, lighting: bool) {
    let (geometry, sample) = include_str!("../surface_outputs/surface_fragment_statistics.wgsl")
        .split_once("    // XOR_BASE_SAMPLE")
        .expect("表面采样边界");
    out.push_str(geometry);
    if lighting {
        out.push_str(sample);
    } else {
        // 普通不透明物体的表面输出只消费法线与粗糙度，基色由后继光照通道独占。
        // 独立概率覆盖与硬 Mask 都必须保留原来的显式梯度和裁切。
        out.push_str("    var sampled = vec4<f32>(1.0);\n    if material.flags.w >= 0.0 || material.coverage.x == 1u {\n");
        out.push_str(&sample.replace("let sampled =", "sampled ="));
        out.push_str("    }\n");
    }
    if lighting {
        out.push_str(RETAIN_OPAQUE);
    }
    out.push_str(COVERAGE_AND_PBR);
    out.push_str(if statistics {
        include_str!("../shaders/scene_surface_statistics.wgsl")
    } else {
        BASE_NORMAL
    });
    // 表面只查降水，主图还需天空光遮蔽。其余沉积、法线和高光过滤顺序一致。
    let variance = if statistics {
        "geometric_variance + texture_variance"
    } else {
        "geometric_variance"
    };
    out.push_str(&format!(r#"    let deposition = weather_deposition(input.world_position,normal,input.normal,material.flags.x,material.flags.w,input.interaction_lighting.x,{lighting});
    normal = weather_ripple(input.world_position,normal,deposition,world_dx,world_dy);
    let roughness = filtered_specular_roughness(
        weather_roughness(clamp(material.pbr.y * sampled_pbr.g, 0.04, 1.0),deposition), {variance});
"#));
}

pub(super) fn main_fragment(statistics: bool) -> String {
    let mut out = String::from(MAIN_ENTRY);
    evaluate(&mut out, statistics, true);
    out.push_str(if statistics {
        "    let emissive_scale=material_sampling.emissive_scale;\n"
    } else {
        "    let emissive_scale=material_sampling.scale_4_pad.xy;\n"
    });
    out.push_str(include_str!("../shaders/scene_surface.wgsl"));
    out
}

pub(in crate::canvas_wgpu::scene) fn append_surface(out: &mut String, statistics: bool) {
    out.push_str(include_str!("../surface_outputs/surface_fragment.wgsl"));
    evaluate(out, statistics, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_coverage_precedes_material_reads_but_follows_derivatives_in_both_consumers() {
        for statistics in [true, false] {
            let main = main_fragment(statistics);
            let mut surface = String::new();
            append_surface(&mut surface, statistics);
            for source in [&main, &surface] {
                let (early, late) = source
                    .split_once("apply_alpha_mask(material, coverage);")
                    .unwrap();
                assert_eq!(early.matches("textureSampleGrad(").count(), 1);
                assert!(early.contains("textureSampleGrad(base_color_texture,"));
                assert!(early.contains("geometric_specular_variance(input.normal)"));
                assert!(late.contains("textureSampleGrad(metallic_roughness_texture,"));
                assert!(!late.contains("dpdx(") && !late.contains("dpdy("));
                assert_eq!(
                    late.contains("surface_texture_normal_variance("),
                    statistics
                );
                assert_eq!(late.matches("weather_deposition(").count(), 1);
            }
            assert!(surface.contains("if material.flags.w >= 0.0 || material.coverage.x == 1u"));
            assert!(!main.contains("if material.flags.w >= 0.0 || material.coverage.x == 1u"));
            assert!(!surface.contains("indirect_environment("));
            assert!(!surface.contains("occlusion_texture"));
            assert!(!surface.contains("emissive_texture"));
            assert!(main.contains("indirect_environment("));
            assert!(main.contains(RETAIN_OPAQUE) && !surface.contains(RETAIN_OPAQUE));
        }
    }
}
