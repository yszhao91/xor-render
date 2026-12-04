//! 公开Python入口验证真实Naga导入/effect；不把类型桩当GPU读取结果。
use super::*;
use crate::native_wgsl::NativeWgslTextureOperation as Op;
#[test]
fn one_slot_can_use_all_operations_with_typed_checked_result_and_cold_roundtrip() {
    let source = r#"
def keep(record: TextureLoad) -> TextureLoad:
    return record
def material():
    coord = uv()
    dx = dpdx(coord)
    dy = dpdy(coord)
    a = texture_grad("base_color",coord,dx,dy)
    b = texture_lod("base_color",coord,0.5)
    c = keep(texture_load_checked("base_color",ivec2(-1,0),-1))
    size = texture_size("base_color")
    levels = texture_levels("base_color")
    color = a.rgb+b.rgb
    if c.valid:
        color += c.value.rgb
    return surface(base_color=color,roughness=float(size.x+levels))
"#;
    let program = compile(source);
    let native = program.as_wgsl().unwrap();
    let imports = &native.emission().unwrap().imports;
    assert_eq!(imports.len(), 5);
    for op in [
        Op::SampleGrad,
        Op::SampleLod,
        Op::LoadChecked,
        Op::Size,
        Op::Levels,
    ] {
        assert_eq!(
            imports
                .iter()
                .filter(|import| import.operation == op)
                .count(),
            1
        );
    }
    assert_eq!(native.reflection().texture_mask, 1);
    assert_eq!(native.reflection().default_uv_mask, 0);
    assert_eq!(
        native.reflection().static_sample_expressions,
        3,
        "查询不计lookup"
    );
    let restored = crate::compile_material_program(&program.artifact(), "resource.wgsl").unwrap();
    assert_eq!(program.digest(), restored.digest());
    assert!(
        native
            .emission()
            .unwrap()
            .exports
            .texture_load_fields
            .iter()
            .all(|field| !field.is_empty())
    );
    assert_ne!(
        native.emission().unwrap().exports.texture_load_fields[0],
        native.emission().unwrap().exports.texture_load_fields[1]
    );
}
#[test]
fn default_lod_uv_and_raw_queries_keep_separate_input_requirements() {
    let query = compile(
        "def material():\n    size=texture_size(\"sheen_roughness\",-1)\n    count=texture_levels(\"sheen_roughness\")\n    return surface(roughness=float(size.x+count))",
    );
    assert_eq!(query.texture_mask(), 1 << 14);
    assert_eq!(query.as_wgsl().unwrap().reflection().default_uv_mask, 0);
    assert_eq!(
        query
            .as_wgsl()
            .unwrap()
            .reflection()
            .static_sample_expressions,
        0
    );
    assert!(!query.uses_uv1());
    let lod =
        compile("def material():\n    return surface(base_color=texture_lod(\"normal\",1.0).rgb)");
    assert_eq!(lod.as_wgsl().unwrap().reflection().default_uv_mask, 2);
    assert!(!lod.as_wgsl().unwrap().reflection().has_derivatives);
}
#[test]
fn source_queries_propagate_level_dependencies_without_stub_constant_proofs() {
    for condition in [
        "texture_levels(\"base_color\")>u32(0)",
        "texture_size(\"base_color\",0).x>u32(0)",
        "texture_load_checked(\"base_color\",ivec2(0),0).valid",
    ] {
        compile(&format!(
            "def material():\n    value=0.0\n    if {condition}:\n        value=dpdx(uv().x)\n    return surface(roughness=value)"
        ));
    }
    for condition in [
        "texture_size(\"base_color\",int(uv().x)).x>u32(0)",
        "texture_load_checked(\"base_color\",ivec2(int(uv().x),0),0).valid",
        "texture_load_checked(\"base_color\",ivec2(0),0).value.x>0.0",
    ] {
        let source = format!(
            "def material():\n    value=0.0\n    if {condition}:\n        value=dpdx(uv().x)\n    return surface(roughness=value)"
        );
        let error = crate::compile_python(&source, "resource-effect.xsl").unwrap_err();
        assert!(error.message.contains("非一致控制流"), "{error}");
        assert_eq!(error.line, 4, "{error}");
    }
}
#[test]
fn explicit_mip_operations_allow_varying_control_but_not_definition_time_resources() {
    compile(
        r#"
def material():
    color=vec3(0.0)
    if uv().x>0.5:
        size=texture_size("base_color",-1)
        loaded=texture_load_checked("base_color",ivec2(-1),-1)
        color=texture_lod("base_color",uv(),1.0).rgb
        if loaded.valid:
            color+=loaded.value.rgb*float(size.x)
    return surface(base_color=color)
"#,
    );
    for expression in [
        "texture_lod(\"base_color\",0.0)",
        "texture_load_checked(\"base_color\",ivec2(0),0)",
        "texture_size(\"base_color\")",
        "texture_levels(\"base_color\")",
    ] {
        reject(
            &format!("A={expression}\ndef material():\n    return surface()"),
            "定义期",
        );
    }
    reject(
        "def material():\n    r=texture_load_checked(\"base_color\",vec2(0.0),0)\n    return surface()",
        "类型不匹配",
    );
    reject(
        "def material():\n    r=texture_size(\"base_color\",0.0)\n    return surface()",
        "类型不匹配",
    );
}
