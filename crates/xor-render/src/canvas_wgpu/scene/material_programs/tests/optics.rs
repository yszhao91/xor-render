//! Graph/Python/Native共同有效端口及真实BSDF/Glass接点；图像由独立GPU门验证。
use super::*;
use crate::production::SpecularAaMode;
use xor_xsl::MaterialSurfaceField as Field;

fn programs() -> Vec<Arc<xor_xsl::CompiledMaterialProgram>> {
    let graph = compiled(
        vec![
            Node {
                id: 1,
                operation: Op::Parameter {
                    parameter: xor_asset::MaterialGraphParameter::SpecularFactor,
                },
            },
            Node {
                id: 2,
                operation: Op::Parameter {
                    parameter: xor_asset::MaterialGraphParameter::SpecularColor,
                },
            },
            Node {
                id: 3,
                operation: Op::Parameter {
                    parameter: xor_asset::MaterialGraphParameter::Ior,
                },
            },
            Node {
                id: 4,
                operation: Op::Constant {
                    value: Value::Scalar(0.4),
                },
            },
        ],
        Output {
            specular_factor: Some(1),
            specular_color: Some(2),
            ior: Some(3),
            roughness: Some(4),
            ..Default::default()
        },
    );
    let python=xor_xsl::compile_xsl("def material():\n    return surface(specular_factor=param(\"specular_factor\"), specular_color=param(\"specular_color\"), ior=param(\"ior\"), roughness=0.4)\n","optics.xsl").unwrap();
    let bits = [Field::SpecularFactor, Field::SpecularColor, Field::Ior]
        .into_iter()
        .fold(4, |mask, f| {
            mask | f.descriptor().surface.unwrap().connected_bit()
        });
    let native = format!(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.specular_factor=p.specular_factor;r.specular_color=p.specular_color;r.ior=p.ior;r.roughness=0.4;r.connected={bits}u;return r;}}"
    );
    let native = Arc::new(xor_xsl::CompiledMaterialProgram::Wgsl(
        xor_xsl::native_wgsl::compile(&native, "optics.wgsl", &Default::default()).unwrap(),
    ));
    vec![graph, python, native]
}

/// 原Naga每入口GlobalUse含完整helper调用闭包；声明存在不等于真实依赖。
fn entry_resources(
    module: &wgpu::naga::Module,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<(u32, u32)>> {
    let info = wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(module)
    .unwrap();
    module
        .entry_points
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let used = info.get_entry_point(index);
            let resources = module
                .global_variables
                .iter()
                .filter_map(|(handle, global)| {
                    let binding = global.binding.as_ref()?;
                    (!used[handle].is_empty()).then_some((binding.group, binding.binding))
                })
                .collect();
            (format!("{:?}:{}", entry.stage, entry.name), resources)
        })
        .collect()
}

#[test]
fn all_frontends_preserve_real_resources_and_one_specular_compose_in_main_and_aov() {
    let baseline_directory = AuthorProgramDirectory::from_programs([constant(0.4)]).unwrap();
    for program in programs() {
        let directory = AuthorProgramDirectory::from_programs([program]).unwrap();
        for storage in [false, true] {
            for family in [0, 2, 4, 7] {
                let original = super::super::super::pipeline::test_author_family_source(
                    storage,
                    true,
                    true,
                    SpecularAaMode::Disabled,
                    family,
                    false,
                    false,
                    false,
                );
                let source = generate_one(&directory.programs()[0], ProgramConsumer::Main, 0x7fff)
                    .unwrap()
                    .apply(original.clone(), ProgramConsumer::Main, storage)
                    .unwrap();
                let module = shaders::validate_program(&source, &directory.programs()[0]);
                // 原author链已共用50/51地形法线Owner；比较同链无光学输出的真实基线。
                let baseline = generate_one(
                    &baseline_directory.programs()[0],
                    ProgramConsumer::Main,
                    0x7fff,
                )
                .unwrap()
                .apply(original, ProgramConsumer::Main, storage)
                .unwrap();
                let old = shaders::validate(baseline.host());
                let resources = |m: &wgpu::naga::Module| {
                    m.global_variables
                        .iter()
                        .filter_map(|(_, g)| g.binding.as_ref().map(|b| (b.group, b.binding)))
                        .collect::<std::collections::BTreeSet<_>>()
                };
                // Native共同IR会删除未用的命名银行(41)；实际入口依赖仍须逐项严格相同。
                assert_eq!(
                    entry_resources(&module),
                    entry_resources(&old),
                    "高光值输出不改变任何入口实际可达资源/强开纹理族"
                );
                let declared = resources(&module);
                let authorized = resources(&old);
                assert_eq!(
                    declared
                        .difference(&authorized)
                        .copied()
                        .collect::<Vec<_>>(),
                    Vec::<(u32, u32)>::new(),
                    "未用声明也不能新增未经原宿主授权的binding"
                );
                assert!(source.host().contains("material.optics.x=ag_optics.ior;"));
                assert!(source
                    .host()
                    .contains("let optics=specular_surface(ag_optics);"));
                if family & 2 != 0 {
                    assert!(source.host().contains("ag_specular_values(sample_material_specular_values(input,material,uv_dx,uv_dy),author_result)"));
                    let (_, function) = module
                        .functions
                        .iter()
                        .find(|(_, f)| f.name.as_deref() == Some("sample_material_specular_values"))
                        .unwrap();
                    assert_eq!(
                        function
                            .expressions
                            .iter()
                            .filter(|(_, e)| matches!(
                                e,
                                wgpu::naga::Expression::ImageSample { .. }
                            ))
                            .count(),
                        2,
                        "仍是原一次A/RGB取样"
                    );
                } else {
                    assert!(!source.host().contains("@binding(23)"));
                }
                if family & 4 != 0 {
                    assert!(source
                        .host()
                        .contains("clamp(material.optics.x-1.0,0.0,0.5)*2.0"));
                    assert!(!source.host().contains("2.0*material.optics.x-2.0"));
                }
            }
            let original = super::super::super::surface_outputs::test_author_surface_source(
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
            let source = generate_one(
                &directory.programs()[0],
                ProgramConsumer::SurfaceRoughness,
                31,
            )
            .unwrap()
            .apply(original, ProgramConsumer::SurfaceRoughness, storage)
            .unwrap();
            shaders::validate_program(&source, &directory.programs()[0]);
            let start = source.host().find("@fragment fn fs_surface(").unwrap();
            let fragment = &source.host()[start
                ..source.host()[start..]
                    .find("\n}")
                    .map_or(source.host().len(), |end| start + end + 2)];
            assert!(
                !fragment.contains("ag_specular_values("),
                "AOV不凭空消费光学输出"
            );
        }
    }
}

#[test]
fn specular_only_texture_ancestors_are_main_dependencies_and_not_aov_dependencies() {
    let graph = compiled(
        vec![
            Node {
                id: 1,
                operation: Op::Sample {
                    slot: Slot::SpecularFactor,
                    uv: None,
                },
            },
            Node {
                id: 2,
                operation: Op::Swizzle {
                    input: 1,
                    components: vec![3],
                },
            },
            Node {
                id: 3,
                operation: Op::Constant {
                    value: Value::Scalar(0.4),
                },
            },
        ],
        Output {
            specular_factor: Some(2),
            roughness: Some(3),
            ..Default::default()
        },
    );
    let directory = AuthorProgramDirectory::from_programs([graph]).unwrap();
    assert!(generate_one(&directory.programs()[0], ProgramConsumer::Main, 31).is_err());
    assert!(generate_one(
        &directory.programs()[0],
        ProgramConsumer::Main,
        31 | (1 << Slot::SpecularFactor.ordinal())
    )
    .is_ok());
    assert!(generate_one(
        &directory.programs()[0],
        ProgramConsumer::SurfaceRoughness,
        31
    )
    .is_ok());
}
