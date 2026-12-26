//! 合成生产者。表面求值和完整光照各引用宿主唯一模板，沿用图材质的原始梯度与覆盖。
use crate::production::SpecularAaMode;
const MARK: &str = "// XOR_SPLIT_LIGHT";
const FIELDS:&str="struct SurfaceValues { @location(4) fixed_light:vec4<f32>, @location(5) ambient_light:vec4<f32>,";

pub(in crate::canvas_wgpu::scene) fn compose(
    src: String,
    quality: SpecularAaMode,
    enabled: bool,
) -> String {
    let src = src.replace("struct SurfaceValues {", FIELDS);
    if !enabled {
        return src;
    }
    let graph = src.contains("// XOR_COMPLETE_TERRAIN");
    // 组 2 的运动和身份属于顶点。片元使用独立布局，不更改实例号、可见目录和动态偏移。
    let src = src
        .replace(
            "if material.flags.w >= 0.0 || material.coverage.x == 1u {",
            "{",
        )
        .replace(
            "input.interaction_lighting.x,false);",
            "input.interaction_lighting.x,true);",
        );
    let scale = match quality {
        crate::production::SpecularAaMode::GeometricAndTexture
        | crate::production::SpecularAaMode::TextureFootprint => "material_sampling.emissive_scale",
        _ => "material_sampling.scale_4_pad.xy",
    };
    let tail = include_str!("../shaders/scene_surface.wgsl");
    let sample = &tail[..tail.find("    // glTF").unwrap()];
    let lighting = &tail[tail.find("var lit = indirect_environment").unwrap()
        ..tail.find("    return vec4<f32>(encode_hdr(lit)").unwrap()];
    let mut material=String::from("let authored_base = material_reflectance(input.color.rgb, material.base_color.rgb, sampled.rgb);");
    let mut sample = sample.to_owned();
    if graph {
        material = material.replace("let authored_base", "var authored_base");
        material.push_str("if (author_result.connected&1u)!=0u {authored_base=material_reflectance(input.color.rgb,author_result.base,vec3<f32>(1.0));}");
        sample = sample
            .replace("let metallic =", "var metallic =")
            .replace("let occlusion =", "var occlusion =");
        sample.push_str(
            "if (author_result.connected&2u)!=0u {metallic=clamp(author_result.metallic,0.0,1.0);}
        if (author_result.connected&16u)!=0u {occlusion=clamp(author_result.occlusion,0.0,1.0);}",
        );
    }
    let lighting = lighting.replace(
        "    lit += emissive;",
        "    let indirect=lit; lit=emissive;",
    );
    // 负值只编码 reverse-Z 远截面精确的零。清零附件始终表示无覆盖。
    let stage = format!(
        r#"
    let hit_depth=select(input.position.z,-1.0,input.position.z==0.0);
    let emissive_scale={scale};
    {sample}
    if debug_view_mode()!=0u && (input.interaction_lighting.x&4u)==0u {{
        result.fixed_light=vec4<f32>(debug_surface_color(input,material,sampled,normal,sampled_pbr,occlusion),hit_depth);
        return result;
    }}
    if material.flags.x>0.5 {{
        let rgb=input.color.rgb*material.base_color.rgb*sampled.rgb+emissive;
        result.fixed_light=vec4<f32>(debug_tool_color(fog_surface_color(rgb,input)),hit_depth);
        return result;
    }}
    {material}
    let base = weather_albedo(authored_base,deposition);
    {lighting}
    result.fixed_light=vec4<f32>(fog_surface_color(lit,input),hit_depth);
    result.ambient_light=vec4<f32>(indirect,split_transmission);
    return result;
"#
    );
    let start = src.find("@fragment fn fs_surface(").unwrap();
    let end = start
        + src[start..]
            .find("return result;")
            .expect("表面输出有返回值");
    let mut src = format!(
        "{}{}{}\n{}\n// XOR_SUN_GRID\nvar<private> split_transmission:f32=1.0;\n",
        &src[..end],
        stage,
        &src[end + "return result;".len()..],
        MARK
    );
    // 高度雾、雨幕、风雪均是线性传输。顺序累乘同一次积分的透射率，散射只进入截距。
    src=src.replace("let shaded=fog.transmittance*color+fog.scattering;", "split_transmission=fog.transmittance; let shaded=fog.transmittance*color+fog.scattering;")
        .replace("return mix(background,source,1.0-exp(-depth));","let amount=1.0-exp(-depth); split_transmission*=1.0-amount; return mix(background,source,amount);");
    src
}

/// 只移动光照资源。Motion 的 9..12 和组 3 的可见目录原位保留。
pub(in crate::canvas_wgpu::scene) fn move_lights(mut source: String) -> String {
    if source.contains(MARK) {
        for slot in [0, 1, 2, 3, 4, 5, 6, 7, 8, 15] {
            source = source.replace(
                &format!("@group(2) @binding({slot})"),
                &format!("@group(4) @binding({slot})"),
            );
        }
    }
    source
}
