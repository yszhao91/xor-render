//! Naga验证生产反应入口与显式MSAA读取；覆盖正确性由实际图像合同观察。
use wgpu::naga::{ImageClass, ScalarKind, TypeInner};

fn parse(source: &str) -> wgpu::naga::Module {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    module
}

#[test]
fn temporal_reactive_shader_validates_material_alpha_and_actual_direct_visible_entries() {
    for storage in [false, true] {
        for full in [false, true] {
            let module = parse(&super::pipeline::source(storage, full, true));
            for name in [
                "fs_reactive_surface",
                "fs_reactive_edge",
                "fs_reactive_highlight",
            ] {
                let entry = module.entry_points.iter().find(|e| e.name == name).unwrap();
                let result = entry.function.result.as_ref().unwrap();
                assert!(matches!(module.types[result.ty].inner,
                    TypeInner::Scalar(scalar) if scalar.kind == ScalarKind::Float && scalar.width == 4));
            }
            assert_eq!(
                module
                    .entry_points
                    .iter()
                    .any(|e| e.name == "vs_scene_visible"),
                storage
            );
        }
    }
}

#[test]
fn temporal_reactive_resolve_has_real_multisampled_source_and_scalar_output() {
    let module = parse(include_str!("max_resolve.wgsl"));
    let (_, source) = module.global_variables.iter().next().unwrap();
    assert!(matches!(
        module.types[source.ty].inner,
        TypeInner::Image {
            class: ImageClass::Sampled {
                kind: ScalarKind::Float,
                multi: true
            },
            ..
        }
    ));
    let entry = module
        .entry_points
        .iter()
        .find(|e| e.name == "fs_reactive_resolve")
        .unwrap();
    assert!(
        matches!(module.types[entry.function.result.as_ref().unwrap().ty].inner,
        TypeInner::Scalar(scalar) if scalar.kind == ScalarKind::Float)
    );
    // IR必须实际消费TextureLoad以及Max，不以硬件平均或CPU假值声明覆盖。
    assert!(
        entry
            .function
            .expressions
            .iter()
            .any(|(_, expression)| matches!(expression, wgpu::naga::Expression::ImageLoad { .. }))
    );
    assert!(
        entry
            .function
            .expressions
            .iter()
            .any(|(_, expression)| matches!(
                expression,
                wgpu::naga::Expression::Math {
                    fun: wgpu::naga::MathFunction::Max,
                    ..
                }
            ))
    );
}
