use super::*;
#[test]
fn integer_3d_multisampled_depth_and_external_loads_preserve_real_texel_types() {
    for (ty, coordinates, tail, result) in [
        ("texture_1d[i32]", "0", ",0", "ivec4"),
        ("texture_2d[u32]", "ivec2(0)", ",0", "uvec4"),
        ("texture_2d_array[f32]", "ivec2(0)", ",0,0", "vec4"),
        ("texture_3d[f32]", "ivec3(0)", ",0", "vec4"),
        ("texture_multisampled_2d[f32]", "ivec2(0)", ",0", "vec4"),
        ("texture_depth_2d", "ivec2(0)", ",0", "f32"),
        ("texture_depth_multisampled_2d", "ivec2(0)", ",0", "f32"),
    ] {
        let source = format!(
            "image:{ty}=resource(group=0,binding=0)\nvalues:array[{result}]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    values[0]=texture_load(image,{coordinates}{tail})"
        );
        let p = compile(&source);
        assert_eq!(p.reflection().entries[0].resources.len(), 2);
    }
    let source = "image:texture_external=resource(group=0,binding=0)\nvalues:array[vec4]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    values[0]=texture_load(image,ivec2(0))";
    compile_with(source, naga::valid::Capabilities::TEXTURE_EXTERNAL);
}
#[test]
fn storage_write_read_write_and_queries_have_separate_declared_permissions_and_real_effects() {
    for (shape, coord, layer) in [
        ("1d", "0", ""),
        ("2d", "ivec2(0)", ""),
        ("2d_array", "ivec2(0)", ",0"),
        ("3d", "ivec3(0)", ""),
    ] {
        let source = format!(
            "image:texture_storage_{shape}[\"rgba32uint\",\"read_write\"]=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value=texture_load(image,{coord}{layer})\n    texture_store(image,{coord}{layer},value+uvec4(1))\n    count=texture_dimensions(image)"
        );
        let p = compile(&source);
        let use_ = p.reflection().entries[0].resources[0];
        assert!(use_.read && use_.write && use_.query);
    }
    let p = compile(
        "image:texture_storage_2d[\"rgba8unorm\",\"read_write\"]=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value=texture_load(image,ivec2(0))",
    );
    let use_ = p.reflection().entries[0].resources[0];
    assert!(use_.read && !use_.write);
    assert!(matches!(
        p.reflection().resources[0].kind,
        ShaderModuleResourceKind::Texture {
            class: ShaderTextureClass::Storage {
                read: true,
                write: true,
                ..
            },
            ..
        }
    ));
}
#[test]
fn view_mip_layer_and_sample_queries_are_typed_without_surface_source_domain_imports() {
    let source = r#"
image:texture_2d_array[f32]=resource(group=0,binding=0)
ms:texture_multisampled_2d[u32]=resource(group=0,binding=1)
values:array[u32]=storage(group=0,binding=2,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    size=texture_dimensions(image,0)
    values[0]=size.x+texture_num_levels(image)+texture_num_layers(image)+texture_num_samples(ms)
"#;
    let p = compile(source);
    assert!(!p.source().contains("xsl_sample_"));
    assert!(p.reflection().entries[0].resources[0].query);
    assert!(p.reflection().entries[0].resources[1].query);
}

#[test]
fn storage_image_effects_and_texture_barriers_use_the_same_uniformity_owner() {
    let declarations =
        "image:texture_storage_2d[\"rgba32uint\",\"read_write\"]=resource(group=0,binding=0)";
    let legal = format!(
        "{declarations}\n@compute(workgroup_size=(4,1,1))\ndef main(index:builtin[uvec3,\"global_invocation_id\"])->None:\n    texture_store(image,ivec2(index.xy),uvec4(1))\n    texture_barrier()\n    value=texture_load(image,ivec2(index.xy))"
    );
    compile(&legal);
    let illegal = legal.replace(
        "    texture_barrier()",
        "    if index.x==u32(0):\n        texture_barrier()",
    );
    let error =
        compile_python_module(&illegal, "texture-barrier.xsl", &Default::default()).unwrap_err();
    assert!(error.message.contains("一致"), "{error}");
}
