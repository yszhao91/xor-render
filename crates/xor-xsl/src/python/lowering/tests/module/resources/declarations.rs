use super::*;
#[test]
fn all_sampled_dimensions_component_types_and_sampler_classes_are_real_resources() {
    for shape in [
        "1d",
        "2d",
        "2d_array",
        "3d",
        "cube",
        "cube_array",
        "multisampled_2d",
    ] {
        for scalar in ["f32", "i32", "u32"] {
            let source = format!(
                "image:texture_{shape}[{scalar}]=resource(group=2,binding=5)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    count=texture_dimensions(image)\n"
            );
            let program = compile_with(&source, naga::valid::Capabilities::CUBE_ARRAY_TEXTURES);
            let resource = &program.reflection().resources[0];
            assert_eq!((resource.group, resource.binding), (2, 5));
            let ShaderModuleResourceKind::Texture {
                dimension,
                arrayed,
                class: ShaderTextureClass::Sampled { kind, multisampled },
            } = resource.kind
            else {
                panic!("真实sampled texture")
            };
            assert_eq!(arrayed, shape.ends_with("_array"));
            assert_eq!(multisampled, shape.starts_with("multisampled_"));
            assert_eq!(
                dimension,
                match shape {
                    "1d" => ShaderTextureDimension::D1,
                    "3d" => ShaderTextureDimension::D3,
                    "cube" | "cube_array" => ShaderTextureDimension::Cube,
                    _ => ShaderTextureDimension::D2,
                }
            );
            assert_eq!(
                kind,
                match scalar {
                    "i32" => crate::shader_module::ShaderScalarKind::Sint,
                    "u32" => crate::shader_module::ShaderScalarKind::Uint,
                    _ => crate::shader_module::ShaderScalarKind::Float,
                }
            );
        }
    }
    let p = compile(
        "a:sampler=resource(group=0,binding=0)\nb:sampler_comparison=resource(group=0,binding=1)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass",
    );
    assert!(matches!(
        p.reflection().resources[0].kind,
        ShaderModuleResourceKind::Sampler { comparison: false }
    ));
    assert!(matches!(
        p.reflection().resources[1].kind,
        ShaderModuleResourceKind::Sampler { comparison: true }
    ));
}
#[test]
fn depth_external_and_storage_declarations_preserve_category_format_and_permissions() {
    for shape in ["2d", "2d_array", "cube", "cube_array", "multisampled_2d"] {
        let source = format!(
            "image:texture_depth_{shape}=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    count=texture_dimensions(image)"
        );
        let p = compile_with(&source, naga::valid::Capabilities::CUBE_ARRAY_TEXTURES);
        assert!(matches!(
            p.reflection().resources[0].kind,
            ShaderModuleResourceKind::Texture {
                class: ShaderTextureClass::Depth { .. },
                ..
            }
        ));
    }
    for shape in ["1d", "2d", "2d_array", "3d"] {
        for access in ["read", "write", "read_write"] {
            let source = format!(
                "image:texture_storage_{shape}[\"rgba8unorm\",\"{access}\"]=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    count=texture_dimensions(image)"
            );
            let p = compile(&source);
            let ShaderModuleResourceKind::Texture {
                class:
                    ShaderTextureClass::Storage {
                        read,
                        write,
                        ref naga29_format,
                        ..
                    },
                ..
            } = p.reflection().resources[0].kind
            else {
                panic!("真实storage纹理")
            };
            assert_eq!(read, access != "write");
            assert_eq!(write, access != "read");
            assert_eq!(naga29_format, "Rgba8Unorm");
        }
    }
    let p = compile_with(
        "image:texture_external=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    count=texture_dimensions(image)",
        naga::valid::Capabilities::TEXTURE_EXTERNAL,
    );
    assert!(matches!(
        p.reflection().resources[0].kind,
        ShaderModuleResourceKind::Texture {
            class: ShaderTextureClass::External,
            ..
        }
    ));
}
#[test]
fn every_storage_format_uses_the_single_naga_format_catalogue() {
    use crate::python::lowering::resources::formats;
    for (name, expected) in formats::entries() {
        let source = format!(
            "image:texture_storage_2d[\"{name}\",\"read_write\"]=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    count=texture_dimensions(image)"
        );
        let p = compile_with(
            &source,
            naga::valid::Capabilities::STORAGE_TEXTURE_16BIT_NORM_FORMATS,
        );
        let ShaderModuleResourceKind::Texture {
            class: ShaderTextureClass::Storage {
                ref naga29_format, ..
            },
            ..
        } = p.reflection().resources[0].kind
        else {
            panic!("storage纹理")
        };
        assert_eq!(naga29_format, &format!("{expected:?}"));
    }
}
