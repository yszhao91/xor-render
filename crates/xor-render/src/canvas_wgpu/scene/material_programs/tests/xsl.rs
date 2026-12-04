//! XSL源实际生成原Main/Surface WGSL，验证动态条件、内建数学、三平面与导数依赖。
use super::*;
use crate::production::SpecularAaMode;

#[test]
fn python_xsl_real_main_and_surface_shader_sources_pass_naga() {
    let source = r#"
def material():
    c = triplanar("base_color",vec3(uv().x,uv().y,0.0),vec3(0.0,0.0,1.0),1.0).rgb
    if param("metallic") > 0.5:
        c = blend_screen(c, vec3(0.1), 0.5)
    else:
        c = desaturate(c, 0.2)
    return surface(base_color=c,roughness=smoothstep(param("roughness"),0.0,1.0))
"#;
    let program = xor_xsl::compile_python(source, "shader.xsl").unwrap();
    assert!(program.as_graph().is_none());
    assert_eq!(
        program
            .as_wgsl()
            .unwrap()
            .reflection()
            .static_sample_expressions,
        3
    );
    let directory = AuthorProgramDirectory::from_programs([program]).unwrap();
    for storage in [false, true] {
        let base = super::super::super::pipeline::test_author_family_source(
            storage,
            true,
            true,
            SpecularAaMode::Disabled,
            0,
            false,
            false,
            false,
        );
        let shader = generate_one(&directory.programs()[0], ProgramConsumer::Main, 31)
            .unwrap()
            .apply(base, ProgramConsumer::Main, storage)
            .unwrap();
        shaders::validate_program(&shader, &directory.programs()[0]);
        let base = super::super::super::surface_outputs::test_author_surface_source(
            storage,
            true,
            true,
            crate::canvas::CanvasAuxiliaryOutputs {
                depth: true,
                normal_roughness: true,
                object_id: true,
                motion_vectors: false,
            },
            false,
            SpecularAaMode::Disabled,
        );
        let shader = generate_one(
            &directory.programs()[0],
            ProgramConsumer::SurfaceRoughness,
            31,
        )
        .unwrap()
        .apply(base, ProgramConsumer::SurfaceRoughness, storage)
        .unwrap();
        shaders::validate_program(&shader, &directory.programs()[0]);
    }
}
