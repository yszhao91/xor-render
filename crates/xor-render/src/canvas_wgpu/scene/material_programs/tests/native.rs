//! 原生函数与图共用Main/Surface模板；Naga验结构/类型，隐式导数由Native准入单独拒绝。
use super::*;
use crate::production::SpecularAaMode;

const SOURCE: &str = r#"
fn helper(x:vec2<f32>)->vec2<f32>{return mat2x2<f32>(1.0,0.0,0.0,1.0)*x;}
fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{
    var values=array<f32,4>(0.5,0.5,0.25,0.0);
    let count=min(u32(max(p.roughness*8.0,0.0)),4u);
    var gain=0.0;
    for(var n=0u;n<count;n+=1u){let enabled:bool=values[n]>0.0;if enabled{gain+=values[n];}}
    var result=XorSurface();
    result.emissive=vec3<f32>(helper(p.emissive_color.xy),p.emissive_color.z)*gain*p.emissive_strength;
    result.roughness=p.roughness;
    result.connected=12u;
    return result;
}
"#;

#[test]
fn native_and_graph_use_original_shader_families_and_real_surface_abi() {
    let program = xor_asset::compile_material_program(
        &xor_asset::MaterialProgramArtifact::Wgsl {
            interface: Default::default(),
            abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
            source: SOURCE.into(),
        },
        "native.wgsl",
    )
    .unwrap();
    let directory =
        AuthorProgramDirectory::from_programs([program.clone(), constant(0.3)]).unwrap();
    for program in directory.programs() {
        for storage in [false, true] {
            for family in [0, 1, 2, 3, 4, 7] {
                let source = super::super::super::pipeline::test_author_family_source(
                    storage,
                    true,
                    true,
                    SpecularAaMode::Disabled,
                    family,
                    false,
                    false,
                    false,
                );
                let source = generate_one(program, ProgramConsumer::Main, 0x7fff)
                    .unwrap()
                    .apply(source, ProgramConsumer::Main, storage)
                    .unwrap();
                shaders::validate_program(&source, program);
            }
            let source = super::super::super::surface_outputs::test_author_surface_source(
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
            let source = generate_one(program, ProgramConsumer::SurfaceRoughness, 31)
                .unwrap()
                .apply(source, ProgramConsumer::SurfaceRoughness, storage)
                .unwrap();
            shaders::validate_program(&source, program);
        }
    }
    assert!(program.as_wgsl().unwrap().reflection().has_loops);
    assert!(!program.uses_uv1());
}
