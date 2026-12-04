use super::*;
#[test]
fn vertex_fragment_direct_and_struct_io_share_typed_attributes_and_real_stages() {
    let source = r#"
class VertexOutput:
    position:builtin[vec4,"position"]
    uv:Annotated[vec2,location(0),interpolate("perspective","centroid")]
image:texture_2d[f32]=resource(group=0,binding=0)
linear:sampler=resource(group=0,binding=1)
@vertex()
def vs(position:location[vec3,0],uv:location[vec2,1])->VertexOutput:
    return VertexOutput(vec4(position,1.0),uv)
@fragment()
def fs(value:VertexOutput)->location[vec4,0]:
    return texture_sample(image,linear,value.uv)
"#;
    let p = compile(source);
    let entries = &p.reflection().entries;
    assert_eq!(
        entries.iter().map(|e| e.stage).collect::<Vec<_>>(),
        vec![ShaderModuleStage::Fragment, ShaderModuleStage::Vertex]
    );
    assert_eq!(entries[0].resources.len(), 2);
    assert!(entries[1].resources.is_empty());
    assert!(p.source().contains("@interpolate(perspective,centroid)"));
}
#[test]
fn direct_position_front_facing_fragment_depth_and_discard_use_the_same_io_contract() {
    let source = r#"
@vertex()
def vs(id:builtin[u32,"vertex_index"])->Annotated[vec4,builtin("position"),invariant()]:
    return vec4(f32(id),0.0,0.0,1.0)
@fragment()
def fs(facing:builtin[bool,"front_facing"])->builtin[f32,"frag_depth"]:
    if not facing:
        discard()
    return 0.5
"#;
    let p = compile(source);
    assert!(p.source().contains("discard;"));
    assert_eq!(p.reflection().entries.len(), 2);
}
#[test]
fn external_base_clamp_is_explicitly_target_gated_not_ordinary_2d_substitution() {
    let source = "image:texture_external=resource(group=0,binding=0)\nlinear:sampler=resource(group=0,binding=1)\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    return texture_sample_base_clamp_to_edge(image,linear,uv)";
    assert!(compile_python_module(source, "external.xsl", &Default::default()).is_err());
    let p = compile_with(source, naga::valid::Capabilities::TEXTURE_EXTERNAL);
    assert!(matches!(
        p.reflection().resources[0].kind,
        ShaderModuleResourceKind::Texture {
            class: ShaderTextureClass::External,
            ..
        }
    ));
}

#[test]
fn shared_graphics_and_storage_image_fixtures_compile_through_public_python_module_entry() {
    let graphics = compile(include_str!("graphics.xsl"));
    assert_eq!(graphics.reflection().entries.len(), 2);
    let storage = compile(include_str!("storage_image.xsl"));
    assert_eq!(storage.reflection().entries[0].name, "transform");
    assert_eq!(storage.reflection().entries[0].resources.len(), 2);
}
