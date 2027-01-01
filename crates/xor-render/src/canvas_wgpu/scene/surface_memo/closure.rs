//! 在链接完成的宿主入口分离材质与光照。只操作已知模板，不改动作者源。
//! 材质求值仍为同一份代码，显式梯度保留在分支外，光照尾部与回退路径共用。
const FIELDS: &str = "@location(6) memo_key:";
const AUTHOR: &str = "var author_result=AuthorSurface();\n";
const READ: &str = include_str!("../memo_read.wgsl");
const WRITE: &str = include_str!("../material_programs/source/memo_write.wgsl");
const BINDINGS: &str = r#"
@group(2) @binding(16) var memo_albedo:texture_2d<f32>;
@group(2) @binding(17) var memo_normal:texture_2d<f32>;
@group(2) @binding(18) var memo_tag:texture_2d<f32>;
fn memo_scalar(extra:vec3<f32>,key:u32,bit:u32,fallback:f32)->f32 {
    let lane=min(countOneBits(key&(bit-1u)),2u);
    let endpoint=(key&0x7fffffffu)>=0x40800000u && (key&(bit<<6u))!=0u;
    return select(select(fallback,1.0-fallback,endpoint),extra[lane],(key&bit)!=0u);
}
fn memo_draw(key:u32)->u32 {
    let value=key&0x7fffffffu;
    return select((value-0x00800000u)>>6u,(value-0x40800000u)>>12u,value>=0x40800000u);
}
"#;

pub(in crate::canvas_wgpu::scene) fn receiver(source: String, l: &wgpu::Limits) -> String {
    if super::supported(l) {
        link_receiver(source, l)
    } else {
        source
    }
}

pub(in crate::canvas_wgpu::scene) fn link_receiver(source: String, l: &wgpu::Limits) -> String {
    let writer = source.contains(FIELDS);
    if !super::capable(l)
        || !source.contains("arrayLength(&material_parameters)")
        || (!writer && !source.contains("// XOR_OPAQUE_CLOSURE"))
    {
        return source;
    }
    let graph = source.contains(AUTHOR);
    if graph
        && (!source.contains("ag_height_15(")
            || !source.contains("let ag_observe_layers=false;")
            || (writer && !source.contains("// XOR_COMPLETE_TERRAIN")))
    {
        return source;
    }
    let result = if writer {
        producer(&source, graph)
    } else {
        consumer(&source, graph)
    };
    let Some(result) = result else {
        return source;
    };
    // Meta.identity.w 仅低三位用于悬停、选择、工具。这里使用插值量的高位传递
    // 可见目录解引用后的真实绘制号。超界统一传哨兵，绝不截断为另一个实例。
    let end = "instance.lighting_layers);";
    assert!(result.contains(end));
    result.replacen(end,&format!("{end}\n    output.interaction_lighting.x=(output.interaction_lighting.x&7u)|(min(instance_slot,16777216u)<<3u);"),1)
}

fn producer(source: &str, graph: bool) -> Option<String> {
    let (head, fs) = source.split_once("@fragment fn fs_surface(")?;
    let (body, end) = fs.split_once("var result: SurfaceValues;")?;
    let body = body
        .replace(
            "if material.flags.w >= 0.0 || material.coverage.x == 1u {",
            "{",
        )
        .replace(
            "input.interaction_lighting.x,false);",
            "input.interaction_lighting.x,true);",
        );
    // AO 的独立槽或 ORM 共读与主图使用同一模板，未绑定时保持 1。
    let scene = include_str!("../shaders/scene_surface.wgsl");
    let occlusion =
        &scene[scene.find("var sampled_occlusion")?..scene.find("var sampled_emissive")?];
    let mut store = String::from(
        r#"
var result: SurfaceValues;
var memo_reflectance=material_reflectance(input.color.rgb,material.base_color.rgb,sampled.rgb);
var memo_metal=clamp(material.pbr.x*sampled_pbr.b,0.0,1.0);
var memo_ao=mix(1.0,sampled_occlusion,material.pbr.z);
"#,
    );
    store.push_str(if graph {r#"
let memo_compatible=(author_result.connected & ~55u)==0u;
if (author_result.connected&1u)!=0u {memo_reflectance=material_reflectance(input.color.rgb,author_result.base,vec3<f32>(1.0));}
if (author_result.connected&2u)!=0u {memo_metal=clamp(author_result.metallic,0.0,1.0);}
if (author_result.connected&16u)!=0u {memo_ao=clamp(author_result.occlusion,0.0,1.0);}
"#}else{"let memo_compatible=true;\n"});
    Some(format!(
        "{head}@fragment fn fs_surface({body}{occlusion}{store}{WRITE}{end}"
    ))
}

fn consumer(source: &str, graph: bool) -> Option<String> {
    let (head, fs) = source.split_once("fn fs_scene(")?;
    let load = if graph {
        "var material = load_material(input);"
    } else {
        "let material = load_material(input);"
    };
    let start = if graph {
        fs.find(AUTHOR)? + AUTHOR.len()
    } else {
        fs.find(load)?
    };
    let finish = fs.find("let emissive_scale=")?;
    let (prefix, tail) = fs.split_at(start);
    let eval = fs.get(start..finish)?;
    if eval.contains("dpdx(")
        || eval.contains("dpdy(")
        || eval.contains("textureSample(")
        || !eval.contains(load)
        || !eval.contains("let reads = material_reads();")
    {
        return None;
    }
    let mut eval = eval
        .replace(load, "")
        .replace("let reads = material_reads();", "");
    for key in ["sampled", "coverage", "normal", "roughness", "deposition"] {
        for qualifier in ["let", "var"] {
            eval = eval.replace(&format!("{qualifier} {key} ="), &format!("{key} ="));
            eval = eval.replace(&format!("{qualifier} {key}="), &format!("{key}="));
        }
    }
    eval = eval.replace("var sampled_pbr = vec4<f32>(1.0);", "");
    let tail = &tail[finish - start..];
    let ao_start = tail.find("var sampled_occlusion")?;
    let ao_end = tail.find("var sampled_emissive")?;
    let ao = tail[ao_start..ao_end].replace(
        "var sampled_occlusion = 1.0;",
        "var sampled_occlusion = 1.0;\n    if !memo_hit {",
    );
    let tail = format!("{}{ao}}}\n    {}", &tail[..ao_start], &tail[ao_end..]);
    let ao_start = tail.find("let occlusion = ")? + "let occlusion = ".len();
    let ao_end = tail.find("*screen_ao_visibility(input.position.xy);")?;
    let tail = format!(
        "{}select({},sampled_pbr.r,memo_hit){}",
        &tail[..ao_start],
        tail.get(ao_start..ao_end)?,
        &tail[ao_end..]
    );
    let tail = tail
        .replace("let metallic = clamp(", "var metallic = clamp(")
        .replace(
            "let occlusion = ",
            "if memo_hit {metallic=resolved_metal;}\n    let occlusion = ",
        );
    let start = tail.find(if graph {
        "var authored_base ="
    } else {
        "let authored_base ="
    })?;
    let end = tail.find("var lit = indirect_environment(")?;
    let base = tail
        .get(start..end)?
        .replace("let base = weather_albedo(", "base = weather_albedo(");
    Some(format!(
        "{head}fn fs_scene({prefix}{load}\n{READ}{eval}\n    }}\n    {}var base=resolved_base;\n    if !memo_hit {{{base}}}\n    {}{BINDINGS}",
        &tail[..start],
        &tail[end..]
    ))
}

#[cfg(test)]
mod tests;
