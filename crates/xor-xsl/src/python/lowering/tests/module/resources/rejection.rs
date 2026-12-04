use super::*;
#[test]
fn invalid_resource_shapes_types_permissions_and_binding_metadata_are_rejected() {
    for source in [
        "image:texture_3d_array[f32]=resource(group=0,binding=0)",
        "image:texture_depth_3d=resource(group=0,binding=0)",
        "image:texture_storage_cube[\"rgba8unorm\",\"write\"]=resource(group=0,binding=0)",
        "image:texture_2d[bool]=resource(group=0,binding=0)",
        "image:texture_storage_2d[\"not_a_format\",\"write\"]=resource(group=0,binding=0)",
        "image:texture_storage_2d[\"rgba8unorm\",\"atomic\"]=resource(group=0,binding=0)",
        "image:texture_2d[f32]=resource(group=\"0) var hacked:u32;\",binding=0)",
        "image:texture_2d[f32]=uniform(group=0,binding=0)",
        "image:f32=resource(group=0,binding=0)",
    ] {
        let source =
            format!("{source}\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass");
        assert!(
            compile_python_module(&source, "非法资源.xsl", &Default::default()).is_err(),
            "{source}"
        );
    }
}
#[test]
fn stage_coords_sampler_class_const_offset_and_opaque_handle_copy_cannot_be_silently_coerced() {
    let cases=[
        format!("{TEX2D}\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value=texture_sample(image,linear,vec2(0.5))"),
        format!("{TEX2D}\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    return texture_sample(image,linear,vec3(uv,0.0))"),
        format!("{TEX2D}\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    return texture_sample_compare(image,linear,uv,0.5)"),
        format!("{TEX2D}\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    offset=ivec2(0)\n    return texture_sample(image,linear,uv,offset)"),
        format!("{TEX2D}\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    alias=image\n    return texture_sample(alias,linear,uv)"),
        "image:texture_storage_2d[\"rgba8unorm\",\"write\"]=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value=texture_load(image,ivec2(0))".into(),
        "image:texture_storage_2d[\"rgba8unorm\",\"read\"]=resource(group=0,binding=0)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    texture_store(image,ivec2(0),vec4(1.0))".into(),
        "@vertex()\ndef main()->builtin[vec4,\"position\"]:\n    discard()\n    return vec4(1.0)".into(),
        "@fragment()\ndef main(v:builtin[uvec3,\"global_invocation_id\"])->location[vec4,0]:\n    return vec4(1.0)".into(),
    ];
    for source in cases {
        assert!(
            compile_python_module(&source, "非法操作.xsl", &Default::default()).is_err(),
            "{source}"
        );
    }
}
#[test]
fn implicit_sampling_in_a_varying_branch_keeps_author_utf8_location_and_shared_uniformity() {
    let source = format!(
        "# 中文前缀\n{TEX2D}\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    if uv.x>0.5:\n        return texture_sample(image,linear,uv)\n    return vec4(0.0)"
    );
    let error = compile_python_module(&source, "中文资源.xsl", &Default::default()).unwrap_err();
    assert_eq!(error.filename, "中文资源.xsl");
    assert_eq!(error.line, 7);
    assert!(error.message.contains("一致"), "{error}");
}
#[test]
fn io_metadata_cannot_insert_raw_wgsl_or_duplicate_attributes() {
    for annotation in [
        "builtin[u32,\"position) var hacked:u32;\"]",
        "Annotated[vec2,location(0),location(1)]",
        "Annotated[vec2,location(0),interpolate(\"not_type\")]",
        "Annotated[vec2,location(0),raw(\"@location(5)\")]",
    ] {
        let source = format!(
            "@fragment()\ndef main(value:{annotation})->location[vec4,0]:\n    return vec4(0.0)"
        );
        assert!(compile_python_module(&source, "非法IO.xsl", &Default::default()).is_err());
    }
}
