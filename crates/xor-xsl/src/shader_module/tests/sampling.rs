use super::*;

#[test]
fn helper_sampling_pairs_keep_real_call_arguments_and_ignore_dead_calls() {
    let source = r#"
@group(0) @binding(0) var first_image:texture_2d<f32>;
@group(0) @binding(1) var second_image:texture_2d<f32>;
@group(0) @binding(2) var nearest_sampler:sampler;
@group(0) @binding(3) var linear_sampler:sampler;
fn read_image(image:texture_2d<f32>, source_sampler:sampler)->vec4<f32>{
 return textureSampleLevel(image,source_sampler,vec2<f32>(0.5),0.0);
}
fn unused(){let result=read_image(second_image,linear_sampler);}
@compute @workgroup_size(1) fn first(){
 let a=read_image(first_image,nearest_sampler);
 let b=read_image(second_image,nearest_sampler);
 let repeated=read_image(first_image,nearest_sampler);
}
@compute @workgroup_size(1) fn second(){let value=read_image(second_image,linear_sampler);}
@compute @workgroup_size(1) fn load_only(){let value=textureLoad(first_image,vec2<i32>(0),0);}
@compute @workgroup_size(1) fn query_only(){let size=textureDimensions(second_image);}
"#;
    let p = compile(source);
    let pair = |texture_resource_index, sampler_resource_index| ShaderModuleSamplingPair {
        texture_resource_index,
        sampler_resource_index,
    };
    assert_eq!(
        p.reflection().entries[0].sampling_pairs,
        vec![pair(0, 2), pair(1, 2)]
    );
    assert_eq!(p.reflection().entries[1].sampling_pairs, vec![pair(1, 3)]);
    assert!(p.reflection().entries[2].sampling_pairs.is_empty());
    assert!(p.reflection().entries[3].sampling_pairs.is_empty());
}

#[test]
fn comparison_sampler_and_specialization_preserve_actual_resource_indices() {
    let source = r#"
@group(0) @binding(0) var shadow_map:texture_depth_2d;
@group(0) @binding(1) var comparison_sampler:sampler_comparison;
@compute @workgroup_size(1) fn main(){
 let depth=textureSampleCompareLevel(shadow_map,comparison_sampler,vec2<f32>(0.5),0.5);
}
"#;
    let p = compile(source);
    assert_eq!(
        p.reflection().entries[0].sampling_pairs,
        vec![ShaderModuleSamplingPair {
            texture_resource_index: 0,
            sampler_resource_index: 1
        }]
    );
    let specialized = specialize_shader_module(&p, "main", &[], Default::default()).unwrap();
    assert_eq!(
        specialized.reflection().entries[0].sampling_pairs,
        p.reflection().entries[0].sampling_pairs
    );
}
