//! 仅CPU装配/ABI合同；这些测试不证明实际GPU producer或无误剔除完成。
use super::*;
mod admission;
mod capacity;
mod paging;

fn validate_shader(source: &str) {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn producer_shaders_and_abi_validate_without_claiming_gpu_execution() {
    validate_shader(&super::shader_source::selection());
    for source in [
        include_str!("shaders/hzb_base.wgsl"),
        include_str!("shaders/hzb_reduce.wgsl"),
    ] {
        validate_shader(source);
    }
    assert_eq!(std::mem::size_of::<catalog::SeedCandidate>(), 8);
    assert_eq!(std::mem::size_of::<catalog::SeedBin>(), 32);
    assert_eq!(std::mem::size_of::<recipes::HzbParams>(), 32);
}

#[test]
fn both_actual_scene_entries_and_seed_export_invariant_position() {
    let source = crate::canvas_wgpu::scene::pipeline::shader_source(true);
    let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap();
    for name in ["vs_scene", "vs_scene_visible", "vs_seed_depth"] {
        let result = module
            .entry_points
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .function
            .result
            .as_ref()
            .unwrap();
        let wgpu::naga::TypeInner::Struct { members, .. } = &module.types[result.ty].inner else {
            panic!("位置必须在输出struct中")
        };
        assert!(members.iter().any(|member| member.binding
            == Some(wgpu::naga::Binding::BuiltIn(
                wgpu::naga::BuiltIn::Position { invariant: true }
            ))));
    }
}

mod material_parameters;
