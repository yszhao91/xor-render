use super::*;
#[test]
fn implicit_bias_level_grad_and_base_clamp_sampling_have_real_fragment_positive_controls() {
    for expression in [
        "texture_sample(image,linear,uv)",
        "texture_sample(image,linear,uv,ivec2(0,0))",
        "texture_sample_bias(image,linear,uv,0.5)",
        "texture_sample_level(image,linear,uv,1.0)",
        "texture_sample_grad(image,linear,uv,vec2(0.01,0.0),vec2(0.0,0.01))",
        "texture_sample_base_clamp_to_edge(image,linear,uv)",
        "texture_gather(1,image,linear,uv)",
        "texture_gather(1,image,linear,uv,ivec2(0,0))",
    ] {
        let p = fragment(TEX2D, expression);
        assert_eq!(p.reflection().entries[0].stage, ShaderModuleStage::Fragment);
        assert_eq!(p.reflection().entries[0].resources.len(), 2);
        assert!(p.source().contains("texture"));
    }
}
#[test]
fn depth_comparison_gather_and_regular_depth_sampling_have_correct_scalar_vector_results() {
    let declarations = "image:texture_depth_2d=resource(group=0,binding=0)\nlinear:sampler=resource(group=0,binding=1)\ncomparison:sampler_comparison=resource(group=0,binding=2)";
    for expression in [
        "vec4(texture_sample(image,linear,uv))",
        "vec4(texture_sample_compare(image,comparison,uv,0.5))",
        "vec4(texture_sample_compare_level(image,comparison,uv,0.5))",
        "texture_gather(image,linear,uv)",
        "texture_gather_compare(image,comparison,uv,0.5)",
    ] {
        fragment(declarations, expression);
    }
}
#[test]
fn handle_helper_parameters_are_bound_directly_and_reachability_is_per_entry() {
    let source = r#"
a:texture_2d[f32]=resource(group=0,binding=0)
b:texture_2d[f32]=resource(group=0,binding=1)
linear:sampler=resource(group=0,binding=2)
def sample_helper(image:texture_2d[f32],s:sampler,uv:vec2)->vec4:
    return texture_sample(image,s,uv)
@fragment()
def first(uv:location[vec2,0])->location[vec4,0]:
    return sample_helper(a,linear,uv)
@fragment()
def second(uv:location[vec2,0])->location[vec4,0]:
    return sample_helper(b,linear,uv)
"#;
    let p = compile(source);
    let r = p.reflection();
    for (entry, binding) in [(&r.entries[0], 0), (&r.entries[1], 1)] {
        let used = entry
            .resources
            .iter()
            .map(|u| r.resources[u.resource_index].binding)
            .collect::<Vec<_>>();
        assert_eq!(used, vec![binding, 2]);
    }
    assert!(
        !p.source()
            .lines()
            .any(|l| l.starts_with("var ") && (l.contains("texture_") || l.contains("sampler")))
    );
}
#[test]
fn explicit_lod_and_gradient_sampling_remain_legal_in_compute_and_varying_fragment_branches() {
    let declarations =
        format!("{TEX2D}\nvalues:array[vec4]=storage(group=0,binding=2,access=\"read_write\")");
    for operation in [
        "texture_sample_level(image,linear,vec2(0.5),0.0)",
        "texture_sample_grad(image,linear,vec2(0.5),vec2(0.01),vec2(0.01))",
    ] {
        compile(&format!(
            "{declarations}\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    values[0]={operation}"
        ));
    }
    fragment(
        TEX2D,
        "texture_sample_grad(image,linear,uv,dpdx(uv),dpdy(uv))",
    );
}

#[test]
fn every_ordinary_sampled_shape_supports_its_actual_coordinate_and_array_layer_form() {
    for (shape, coord, layer) in [
        ("1d", "0.5", ""),
        ("2d", "uv", ""),
        ("2d_array", "uv", ",0"),
        ("3d", "vec3(uv,0.5)", ""),
        ("cube", "vec3(uv,1.0)", ""),
        ("cube_array", "vec3(uv,1.0)", ",0"),
    ] {
        for operation in [
            format!("texture_sample(image,linear,{coord}{layer})"),
            format!("texture_sample_level(image,linear,{coord}{layer},0.0)"),
        ] {
            let source = format!(
                "image:texture_{shape}[f32]=resource(group=0,binding=0)\nlinear:sampler=resource(group=0,binding=1)\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    return {operation}"
            );
            compile_with(&source, naga::valid::Capabilities::CUBE_ARRAY_TEXTURES);
        }
    }
}
