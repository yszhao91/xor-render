//! 风动遮挡预写只读取原表面覆盖前缀。拼接发生在导数、面积覆盖与材质槽最终链接之前。
use crate::canvas_wgpu::scene::pipeline::material_evaluation;

pub(super) fn append(mut source: String) -> String {
    // 从同一模板取得真实透明度、UV 变换与显式梯度。后面的 PBR/天气在此入口不执行。
    let mut surface = String::new();
    material_evaluation::append_surface(&mut surface, false);
    let end = "apply_alpha_mask(material, coverage);";
    let (prefix, _) = surface.split_once(end).expect("内建表面需要覆盖裁剪");
    source.push_str("\n@fragment fn fs_wind_depth(vertex: ScreenSurfaceOutput, @builtin(front_facing) front: bool) -> SurfaceValues {\n");
    source.push_str(prefix);
    source.push_str(end);
    // 输出与同一通道兼容，管线对每一个颜色槽都禁写。
    source.push_str("\n    return SurfaceValues();\n}\n");
    source
}

#[cfg(test)]
mod tests {
    use crate::{
        canvas::CanvasAuxiliaryOutputs,
        canvas_wgpu::scene::{alpha_coverage, split_light, surface_outputs::shader, wind},
        production::SpecularAaMode,
    };

    #[test]
    fn position_entry_links_with_real_wind_storage_and_both_visibility_routes() {
        let outputs = CanvasAuxiliaryOutputs {
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
            ..Default::default()
        };
        let q = SpecularAaMode::GeometricAndTexture;
        let raw = shader::source_for_quality_layout(true, true, true, outputs, true, q);
        let source = split_light::visible_producer(
            split_light::compose(wind::shader::compose(raw), q, true),
            true,
            false,
        ) + include_str!("position.wgsl");
        for probability in [false, true] {
            let src =
                split_light::move_lights(alpha_coverage::source::compose(&source, probability));
            let module = wgpu::naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
            for name in ["vs_position", "vs_position_visible"] {
                let entry = module.entry_points.iter().find(|p| p.name == name).unwrap();
                assert_eq!(entry.function.arguments.len(), 2);
            }
        }
    }

    #[test]
    fn depth_uses_the_original_wind_position_and_mask_without_lighting() {
        let outputs = CanvasAuxiliaryOutputs {
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
            ..Default::default()
        };
        let q = SpecularAaMode::GeometricAndTexture;
        let raw = shader::source_for_quality_layout(true, true, true, outputs, true, q);
        let source = super::append(split_light::compose(wind::shader::compose(raw), q, true));
        for probability in [false, true] {
            let src =
                split_light::move_lights(alpha_coverage::source::compose(&source, probability));
            let entry = src
                .split_once("fn fs_wind_depth(")
                .unwrap()
                .1
                .split_once("return SurfaceValues();")
                .unwrap()
                .0;
            assert_eq!(entry.matches("textureSampleGrad(").count(), 1);
            assert!(entry.contains(if probability {
                "apply_material_coverage("
            } else {
                "apply_alpha_mask("
            }));
            for unwanted in [
                "weather_deposition(",
                "shadow_visibility(",
                "indirect_environment(",
                "normal_texture,",
            ] {
                assert!(!entry.contains(unwanted));
            }
            let module = wgpu::naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}
