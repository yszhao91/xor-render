//! 直接单程序调用必须一致执行导数，并保持宿主接点及联合源码预算负控。
use super::*;
use crate::canvas_wgpu::scene::material_programs::generate_one;

fn program(value: f32) -> std::sync::Arc<xor_asset::CompiledMaterialProgram> {
    let source = format!(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.roughness=dpdx(i.uv0).x+{value};r.connected=4u;return r;}}"
    );
    std::sync::Arc::new(xor_asset::CompiledMaterialProgram::Wgsl(
        xor_xsl::native_wgsl::compile(&source, "derivative.wgsl", &Default::default()).unwrap(),
    ))
}

fn source() -> String {
    crate::canvas_wgpu::scene::pipeline::test_author_family_source(
        false,
        true,
        true,
        crate::production::SpecularAaMode::Disabled,
        0,
        false,
        false,
        false,
    )
}

#[test]
fn direct_native_derivative_body_has_no_directory_dispatch_or_post_generation_specialization() {
    for value in [0.3, 0.4] {
        let program = program(value);
        let patch = generate_one(&program, ProgramConsumer::Main, 31).unwrap();
        assert!(!patch.prelude.contains("switch"));
        assert!(!patch.prelude.contains("case "));
        let shader = patch.apply(source(), ProgramConsumer::Main, false).unwrap();
        assert!(!shader.host().contains("author_selector"));
        assert!(shader.host().contains("dpdx("));
        crate::canvas_wgpu::scene::material_programs::tests::shaders::validate_program(
            &shader, &program,
        );
    }
}

#[test]
fn original_joint_source_budget_and_exact_host_anchor_still_reject_invalid_candidates() {
    let limit = super::super::generate::MAX_SOURCE_BYTES;
    assert!(super::super::generate::check_capacity(limit, 0).is_ok());
    assert!(super::super::generate::check_capacity(limit, 1).is_err());
    assert!(super::super::generate::check_capacity(usize::MAX, 1).is_err());
    let broken = source().replace("let material = load_material(input);", "");
    assert!(generate_one(&program(0.3), ProgramConsumer::Main, 31)
        .unwrap()
        .apply(broken, ProgramConsumer::Main, false)
        .is_err());
    let mut oversized = source();
    oversized.push_str(&" ".repeat(limit));
    assert!(generate_one(&program(0.3), ProgramConsumer::Main, 31)
        .unwrap()
        .apply(oversized, ProgramConsumer::Main, false)
        .is_err());
}

#[test]
fn native_host_plan_cannot_be_rebound_to_a_different_author_with_the_same_interface() {
    let first = program(0.3);
    let other = program(0.4);
    let plan = generate_one(&first, ProgramConsumer::Main, 31)
        .unwrap()
        .apply(source(), ProgramConsumer::Main, false)
        .unwrap();
    assert!(plan
        .into_gpu(
            Some(&other),
            Some(xor_xsl::shader_module::ShaderModuleTarget::baseline())
        )
        .is_err());
}

#[test]
fn mask_links_only_its_pure_root_in_shadow_and_checks_the_author_digest() {
    use crate::canvas_wgpu::scene::material_programs::{
        mask_source, tests::shaders::validate_program,
    };
    let author = xor_xsl::compile_xsl(
        "def material():\n    return surface(roughness=time_seconds())\ndef material_mask():\n    normal = uv().x\n    return normal * normal\n",
        "independent-mask.xsl",
    ).unwrap();
    let main = generate_one(&author, ProgramConsumer::Main, 31)
        .unwrap()
        .apply(source(), ProgramConsumer::Main, false)
        .unwrap();
    validate_program(&main, &author);
    let shadow = mask_source(&author, source()).unwrap();
    validate_program(&shadow, &author);
    assert!(!shadow.host().contains("ag1_native_input"));
    assert!(shadow.host().contains("xsl_effective_hard_mask(material, material_mask_opacity(material, shadow_sample, input.alpha), input.uv.xy)"));
    assert!(shadow.into_gpu(Some(&program(0.2)), None).is_err());
    assert!(mask_source(&program(0.2), source()).is_err());
}
