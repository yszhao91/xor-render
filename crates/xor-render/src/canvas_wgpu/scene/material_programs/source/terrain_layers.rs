//! 正式atlas采样代码仅沿基础三槽；资源生命周期、角色与采样驻留由原材质族拥有。
use super::sampling;
pub(super) const PROJECTIONS: [(&str, &str, &str, &str); 3] = [
    (
        "vec2<f32>(-P.z*signs.x,P.y)",
        "vec3<f32>(0.0,0.0,-signs.x)",
        "vec3<f32>(0.0,1.0,0.0)",
        "vec3<f32>(signs.x,0.0,0.0)",
    ),
    (
        "vec2<f32>(P.x,-P.z*signs.y)",
        "vec3<f32>(1.0,0.0,0.0)",
        "vec3<f32>(0.0,0.0,-signs.y)",
        "vec3<f32>(0.0,signs.y,0.0)",
    ),
    (
        "vec2<f32>(P.x*signs.z,P.y)",
        "vec3<f32>(signs.z,0.0,0.0)",
        "vec3<f32>(0.0,1.0,0.0)",
        "vec3<f32>(0.0,0.0,signs.z)",
    ),
];
pub(super) const STOCHASTIC_AXES: &str =
    "max(pow(abs(g),vec3<f32>(4.0))-vec3<f32>(0.001),vec3<f32>(0.0))";
pub(super) fn function(slot: u32, arm_layer: Option<u8>, stochastic: bool) -> String {
    let (_, texture, sampler, _) = sampling::slot_info(slot);
    let mut code = match arm_layer {
        Some(layer) => format!(
            "fn ag_terrain_arm_{layer}(p:vec3<f32>,g:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>,meters:vec3<f32>,border:f32)->vec4<f32>{{\n"
        ),
        None => format!(
            "fn ag_terrain_{slot}(p:vec3<f32>,g:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>,weights:vec3<f32>,meters:vec3<f32>,border:f32)->vec3<f32>{{\n"
        ),
    };
    code.push_str("let signs=select(vec3<f32>(-1.0),vec3<f32>(1.0),g>=vec3<f32>(0.0));");
    let axis_weights = if stochastic {
        // 接近平缓或垂直的表面，投影权重连续衰减至零后跳过该轴的三份样本。
        STOCHASTIC_AXES
    } else {
        "pow(abs(g),vec3<f32>(4.0))"
    };
    code.push_str(&format!("let aw={axis_weights};let axes=aw/max(dot(aw,vec3<f32>(1.0)),0.000001);var result=VECTOR<f32>(0.0);\n"));
    for layer in 0..3 {
        if arm_layer.is_some_and(|selected| usize::from(selected) != layer) {
            continue;
        }
        let field = ["x", "y", "z"][layer];
        let offset = ["vec2<f32>(0.0)", "vec2<f32>(0.5,0.0)", "vec2<f32>(0.0,0.5)"][layer];
        if stochastic && arm_layer.is_none() {
            code.push_str(&format!("if weights.{field} != 0.0 "));
        }
        code.push_str(&format!("{{let inverse=1.0/meters.{field};let span=0.5-2.0*border;let origin={offset};var projected=VECTOR<f32>(0.0);\n"));
        for (index, (uv, t, b, axis)) in PROJECTIONS.into_iter().enumerate() {
            let coord = uv.replace('P', "p");
            let gx = uv.replace('P', "dx");
            let gy = uv.replace('P', "dy");
            let weight = ["x", "y", "z"][index];
            if stochastic {
                code.push_str(&format!("if axes.{weight} > 0.0 "));
            }
            // fract前导数决定LOD；ceil(LOD)像素中心限幅覆盖trilinear两层，最终1×1混层绝不采样。
            // 随机采样提前平滑收紧边界，在相邻两个 mip 都不跨层；最后连续收敛到图块中心。
            let safe_level = if stochastic {
                "min(lod+1.0,maximum)"
            } else {
                "ceil(lod)"
            };
            code.push_str(&format!("{{let gx={gx}*inverse*span;let gy={gy}*inverse*span;let dimensions=vec2<f32>(textureDimensions({texture}));let maximum=min(f32(textureNumLevels({texture})-1u),log2(min(dimensions.x,dimensions.y))-1.0);"));
            if stochastic {
                code.push_str("let shape=ag_terrain_filter(gx*dimensions,gy*dimensions,dimensions.x*span);let footprint=shape.footprint;let lod=ag_terrain_phase_lod(footprint,dimensions.x*span,maximum);");
            } else {
                code.push_str("let footprint=max(length(gx*dimensions),length(gy*dimensions));let lod=clamp(log2(max(footprint,1.0)),0.0,maximum);");
            }
            code.push_str(&format!(
                "let margin=vec2<f32>(0.5*exp2({safe_level}))/dimensions;"
            ));
            if stochastic {
                // 方形图集上的四分之一转等距，三个材质通道复用同一像素投影。
                let normal_map = slot == 1;
                code.push_str(&format!("let sample=ag_terrain_filtered({texture},{sampler},{coord}*inverse,origin,border,margin,lod,{normal_map},shape)SWIZZLE;\n"));
            } else {
                code.push_str(&format!("let coordinate=origin+clamp(vec2<f32>(border)+fract({coord}*inverse)*span,margin,vec2<f32>(0.5)-margin);let sample=textureSampleLevel({texture},{sampler},coordinate,lod)SWIZZLE;\n"));
            }
            if slot == 1 {
                let normal = if stochastic {
                    format!("ag_terrain_meso({texture},{sampler},{coord}*inverse,origin,border,dimensions,span,max(length(gx*dimensions),length(gy*dimensions)),maximum,sample)")
                } else {
                    "sample".into()
                };
                code.push_str(&format!("let n=normalize({normal}*2.0-vec3<f32>(1.0));projected+=ag_terrain_whiteout(n,g,{t},{b},{axis})*axes.{weight};"));
            } else {
                code.push_str(&format!("projected+=sample*axes.{weight};"));
            }
            code.push_str("}\n");
        }
        if arm_layer.is_some() {
            code.push_str("result=projected;}\n");
        } else {
            code.push_str(&format!("result+=projected*weights.{field};}}\n"));
        }
    }
    code.push_str(if slot == 1 {
        "return normalize(result);}"
    } else {
        "return result;}"
    });
    code.replace("VECTOR", if arm_layer.is_some() { "vec4" } else { "vec3" })
        .replace("SWIZZLE", if arm_layer.is_some() { "" } else { ".rgb" })
}
