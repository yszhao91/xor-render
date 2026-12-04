use super::*;
use crate::production::SpecularAaMode as Quality;
use wgpu::naga::{self, TypeInner};

pub(super) fn validate(source: &str) -> naga::Module {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    module
}

/// Native必须验证实际链接IR；Graph仍验证原WGSL，不拿可信零桥的文本parse冒作者接通。
pub(in crate::canvas_wgpu::scene::material_programs) fn validate_program(
    source: &ProgramShaderSource,
    program: &xor_asset::CompiledMaterialProgram,
) -> naga::Module {
    let source = source
        .clone()
        .into_gpu(
            Some(program),
            Some(xor_xsl::shader_module::ShaderModuleTarget::baseline()),
        )
        .unwrap();
    let module = match source {
        wgpu::ShaderSource::Naga(module) => module.into_owned(),
        wgpu::ShaderSource::Wgsl(source) => return validate(&source),
        _ => panic!("作者source只应沿原WGSL或已链接Native IR"),
    };
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{error:?}"));
    module
}
fn span(module: &naga::Module, name: &str) -> u32 {
    let (_, t) = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some(name))
        .unwrap();
    let TypeInner::Struct { span, .. } = t.inner else {
        panic!("实际Uniform结构")
    };
    span
}

#[test]
fn e90_author_graph_real_shader_families_validate_uniform_gradients_and_surface_reachability(
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    let directory = AuthorProgramDirectory::from_programs([sampled(Slot::BaseColor)])?;
    for storage in [false, true] {
        for (family, layers, ao, local, quality) in [
            (0, false, false, false, Quality::Disabled),
            (1, false, false, false, Quality::GeometricAndTexture),
            (2, false, false, false, Quality::TextureFootprint),
            (3, false, false, false, Quality::Disabled),
            (4, false, false, false, Quality::Disabled),
            (7, false, false, false, Quality::Disabled),
            (0, true, true, true, Quality::Disabled),
            (7, true, true, true, Quality::GeometricAndTexture),
        ] {
            let original = super::super::super::pipeline::test_author_family_source(
                storage, true, true, quality, family, layers, ao, local,
            );
            let source = generate_one(&directory.programs()[0], ProgramConsumer::Main, 31)?.apply(
                original,
                ProgramConsumer::Main,
                storage,
            )?;
            let module = validate(source.host());
            assert_eq!(span(&module, "MaterialParams"), 224);
            // 与真实CPU上传布局逐族对照，避免ABI升级后残留固定字节断言。
            assert_eq!(
                u64::from(span(&module, "SceneParams")),
                super::super::super::parameters::SCENE_PARAMS_SIZE
            );
            assert!(module.entry_points.iter().any(|e| e.name == "fs_scene"));
            let surface = super::super::super::surface_outputs::test_author_surface_source(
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
                quality,
            );
            let surface = generate_one(
                &directory.programs()[0],
                ProgramConsumer::SurfaceRoughness,
                31,
            )?
            .apply(surface, ProgramConsumer::SurfaceRoughness, storage)?;
            assert!(validate(surface.host())
                .entry_points
                .iter()
                .any(|e| e.name == "fs_surface"));
        }
    }
    // Main扩展输出和Surface roughness分别做可达门；不能用整个图mask误拒合法AOV。
    let extension = AuthorProgramDirectory::from_programs([sampled(Slot::ClearcoatFactor)])?;
    assert!(generate_one(&extension.programs()[0], ProgramConsumer::Main, 31).is_err());
    assert!(generate_one(
        &extension.programs()[0],
        ProgramConsumer::Main,
        31 | (7 << 5)
    )
    .is_ok());
    assert!(generate_one(
        &extension.programs()[0],
        ProgramConsumer::SurfaceRoughness,
        31
    )
    .is_ok());
    // 一个真实完整族覆盖所有固定槽的Texture/Sampler/UV-bank字段，不仅检验字符串生成。
    let all_slots = AuthorProgramDirectory::from_programs([sample_all_slots()])?;
    for storage in [false, true] {
        let original = super::super::super::pipeline::test_author_family_source(
            storage,
            true,
            true,
            Quality::Disabled,
            7,
            true,
            false,
            false,
        );
        let source = generate_one(&all_slots.programs()[0], ProgramConsumer::Main, 0x7fff)?.apply(
            original,
            ProgramConsumer::Main,
            storage,
        )?;
        validate(source.host());
    }
    Ok(())
}

fn sample_all_slots() -> std::sync::Arc<xor_asset::CompiledMaterialProgram> {
    let slots = [
        Slot::BaseColor,
        Slot::Normal,
        Slot::MetallicRoughness,
        Slot::Occlusion,
        Slot::Emissive,
        Slot::ClearcoatFactor,
        Slot::ClearcoatRoughness,
        Slot::ClearcoatNormal,
        Slot::SpecularFactor,
        Slot::SpecularColor,
        Slot::Transmission,
        Slot::VolumeThickness,
        Slot::Anisotropy,
        Slot::SheenColor,
        Slot::SheenRoughness,
    ];
    let mut nodes = Vec::new();
    let mut total = None;
    for (i, slot) in slots.into_iter().enumerate() {
        let id = i as u32 * 3;
        nodes.push(Node {
            id,
            operation: Op::Sample { slot, uv: None },
        });
        nodes.push(Node {
            id: id + 1,
            operation: Op::Swizzle {
                input: id,
                components: vec![0, 1, 2],
            },
        });
        total = Some(if let Some(a) = total {
            nodes.push(Node {
                id: id + 2,
                operation: Op::Add { a, b: id + 1 },
            });
            id + 2
        } else {
            id + 1
        });
    }
    compiled(
        nodes,
        Output {
            base_color: total,
            ..Default::default()
        },
    )
}
