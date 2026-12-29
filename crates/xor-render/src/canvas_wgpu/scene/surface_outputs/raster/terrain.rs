//! 地表专用编译分支只改变内建的完整微高度表面。普通作者、植被和主图均不匹配。
fn complete(source: &str) -> bool {
    source.contains("// XOR_COMPLETE_TERRAIN") && source.contains("fn ag_height_15(")
}

mod demand;
#[cfg(all(test, debug_assertions))]
pub(in crate::canvas_wgpu::scene) use demand::apply as guard_terrain_inputs;
pub(super) fn weather(mut source: String) -> String {
    if complete(&source)
        && source.contains("result.surface_response=")
        && std::env::var("XOR_RENDER_SURFACE_FLOW").as_deref() == Ok("full")
    {
        demand::apply(&mut source);
        #[cfg(debug_assertions)]
        eprintln!(
            "[SurfaceFlow] demand={} normal_guard={}",
            source.contains("let ag_override_pbr="),
            source.contains("if !terrain_frame.fine ")
        );
    }
    if cfg!(debug_assertions)
        && std::env::var("XOR_RENDER_SURFACE_COST").as_deref() == Ok("full")
        && complete(&source)
        && matches!(
            std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref(),
            Ok("weather" | "combined")
        )
    {
        source = source.replace(
            "const TERRAIN_WEATHER_FAST=false;",
            "const TERRAIN_WEATHER_FAST=true;",
        );
    }
    source
}

// 仅供开发版离屏分项计时，生产环境没有这些消融替换。
#[cfg(debug_assertions)]
pub(in crate::canvas_wgpu::scene) fn observe(source: &mut String, mode: &str) {
    if !complete(source) || !source.contains("result.surface_response=") {
        return;
    }
    let plan = std::env::var("XOR_RENDER_TERRAIN_PLAN").unwrap_or_default();
    let before = source.len();
    match mode {
        "terrain-single" => {
            // 贡献顺序不变，仅第一层执行采样。法线回退到有效方向。
            for layer in [1, 2] {
                let marker = format!("ag_layer{layer}=ag_height_15(");
                let start = source.find(&marker).expect("缺少独立层");
                let end = start + source[start..].find(';').unwrap();
                source.replace_range(
                    start..end,
                    &format!("ag_layer{layer}.s1=vec3<f32>(0.0,1.0,0.0)"),
                );
            }
        }
        "terrain-point" => {
            // 每个子足迹使用一个未旋转相位，保留全部层、投影轴、显式 LOD 与各向异性。
            let start = source.find("fn ag_group_sample_15(").unwrap();
            let begin = start
                + source[start..]
                    .find("let tri=ag_terrain_triangle(uv);")
                    .unwrap();
            let end = begin + source[begin..].find("r.s1=mix(").unwrap();
            source.replace_range(begin..end,r#"
let coord=origin+clamp(vec2<f32>(border)+fract(uv)*(0.5-2.0*border),margin,vec2<f32>(0.5)-margin);
if (enabled&1u)!=0u {r.s0=textureSampleLevel(base_color_texture,material_sampler,coord,lod).rgb;}
if (enabled&2u)!=0u {r.s1=textureSampleLevel(normal_texture,normal_sampler,coord,lod).rgb;}
if (enabled&4u)!=0u {r.s2=textureSampleLevel(metallic_roughness_texture,metallic_roughness_sampler,coord,lod);}
"#);
        }
        "terrain-normal" => {
            for i in 0..3 {
                let tap = format!(
                    "textureSampleLevel(normal_texture,normal_sampler,tap{i}.coordinate,lod)"
                );
                *source = source.replace(&tap, "vec4<f32>(0.5,0.5,1.0,1.0)");
            }
            // 不产生 return 后不可达的 WGSL。
            let start = source.find("fn ag_terrain_meso(").unwrap();
            let i = start + source[start..].find("let blend=").unwrap();
            let end = i + source[i..].find("\n}").unwrap();
            source.replace_range(i..end, "return fine;");
        }
        "terrain-dry" => {
            *source = source.replace("let deposit=lit &&", "let deposit=false && lit &&");
        }
        _ => {}
    }
    if matches!(
        mode,
        "terrain-single" | "terrain-normal" | "terrain-point" | "terrain-dry"
    ) {
        assert_ne!(source.len(), before, "未生效的诊断分支");
    }
    eprintln!(
        "[TerrainSurface] mode={mode} plan={plan} active_loop={} shared_rows={} static_group={} cached_phase={}",
        source.contains("let ag_index=firstTrailingBit"),
        source.contains("let ag_row=select"),
        source.contains("let ag_static=ag_static_15("),
        source.contains("var ag_phases:AgPhase15;")
    );
}
