//! 精确类型和原floatbits生成；不解释作者字符串或引入隐式扩维。
use super::super::directory::error;
use crate::canvas_wgpu::CanvasRenderError;
use xor_asset::{
    CompiledMaterialGraph, MaterialGraphOperation as Op, MaterialGraphParameter as P,
    MaterialGraphValue as V,
};

pub(super) fn expression(
    graph: &CompiledMaterialGraph,
    node: usize,
    prefix: &str,
    material: &str,
) -> Result<String, CanvasRenderError> {
    let name = |i: u32| format!("{prefix}{i}");
    let instruction = &graph.instructions()[node];
    Ok(match &instruction.operation {
        Op::Constant { value } => constant(*value),
        Op::Parameter { parameter } => format!(
            "{material}.{}",
            match parameter {
                P::BaseColor => "base_color",
                P::Metallic => "pbr.x",
                P::Roughness => "pbr.y",
                P::EmissiveColor => "emissive.rgb",
                P::EmissiveStrength => "emissive.w",
                P::OcclusionStrength => "pbr.z",
                P::SpecularFactor => "specular.w",
                P::SpecularColor => "specular.xyz",
                P::Ior => "optics.x",
            }
        ),
        Op::Uv { tex_coord } => if *tex_coord == 0 {
            "input.uv.xy"
        } else {
            "input.uv.zw"
        }
        .into(),
        Op::TerrainColorVariation {
            color,
            scales_m,
            strengths,
        } => format!(
            "ag_terrain_color_variation({},terrain_material_position.xz,terrain_material_dx.xz,terrain_material_dy.xz,{},{})",
            name(*color),
            name(*scales_m),
            name(*strengths)
        ),
        Op::TerrainWeights {
            slope,
            height,
            macro_scale,
        } => format!(
            "ag_terrain_weights(terrain_material_position,terrain_frame.base,{},{},{})",
            name(*slope),
            name(*height),
            name(*macro_scale)
        ),
        op @ Op::TerrainSample { slot, .. } => format!(
            "ag_terrain_{}({})",
            slot.ordinal(),
            terrain_sample_arguments(op, prefix)
        ),
        Op::TerrainArmSample {
            layer,
            meters_per_tile,
            gutter_fraction,
        } => format!(
            "ag_terrain_arm_{layer}(terrain_material_position,normalize(terrain_frame.base),terrain_material_dx,terrain_material_dy,{},{})",
            name(*meters_per_tile),
            constant(V::Scalar(*gutter_fraction))
        ),
        Op::TerrainHeightWeights {
            weights,
            arm_samples,
            strength,
            transition,
        } => format!(
            "ag_terrain_height_weights({},vec3<f32>({}.a,{}.a,{}.a),{},{})",
            name(*weights),
            name(arm_samples[0]),
            name(arm_samples[1]),
            name(arm_samples[2]),
            name(*strength),
            name(*transition)
        ),
        Op::TerrainArmBlend {
            weights,
            arm_samples,
        } => format!(
            "({}.rgb*{}.x+{}.rgb*{}.y+{}.rgb*{}.z)",
            name(arm_samples[0]),
            name(*weights),
            name(arm_samples[1]),
            name(*weights),
            name(arm_samples[2]),
            name(*weights)
        ),
        Op::Add { a, b } => format!("({}+{})", name(*a), name(*b)),
        Op::Subtract { a, b } => format!("({}-{})", name(*a), name(*b)),
        Op::Multiply { a, b } => format!("({}*{})", name(*a), name(*b)),
        Op::Divide { a, b } => format!("({}/{})", name(*a), name(*b)),
        Op::Dot { a, b } => format!("dot({},{})", name(*a), name(*b)),
        Op::Math { function, input } => {
            use xor_asset::MaterialGraphMath as M;
            let function = match function {
                M::Abs => "abs",
                M::Floor => "floor",
                M::Fract => "fract",
                M::Sin => "sin",
                M::Cos => "cos",
                M::Sqrt => "sqrt",
                M::Exp => "exp",
                M::Log => "log",
                M::Normalize => "normalize",
                M::Length => "length",
            };
            format!("{function}({})", name(*input))
        }
        Op::CompareMask { comparison, a, b } => {
            use xor_asset::MaterialGraphComparison as C;
            let symbol = match comparison {
                C::Equal => "==",
                C::NotEqual => "!=",
                C::Less => "<",
                C::LessEqual => "<=",
                C::Greater => ">",
                C::GreaterEqual => ">=",
            };
            format!("select(0.0,1.0,{}{}{})", name(*a), symbol, name(*b))
        }
        Op::Select {
            mask,
            accept,
            reject,
        } => format!(
            "select({},{},{}!=0.0)",
            name(*reject),
            name(*accept),
            name(*mask)
        ),
        Op::Mix { a, b, factor } => format!("mix({},{},{})", name(*a), name(*b), name(*factor)),
        // 明确min(max())操作，动态反序界也不触WGSL clamp的前置条件。
        Op::Clamp {
            value,
            minimum,
            maximum,
        } => format!(
            "min(max({},{}),{})",
            name(*value),
            name(*minimum),
            name(*maximum)
        ),
        Op::Swizzle { input, components } => {
            if graph.instructions()[*input as usize].value_type.width() == 1 {
                name(*input)
            } else {
                let suffix: String = components
                    .iter()
                    .map(|i| ['x', 'y', 'z', 'w'][*i as usize])
                    .collect();
                format!("{}.{suffix}", name(*input))
            }
        }
        Op::Splat { input, width } => format!("vec{width}<f32>({})", name(*input)),
        Op::Sample { .. } => return Err(error("UV依赖不得读取Sample结果")),
    })
}
pub(super) fn terrain_sample_arguments(op: &Op, prefix: &str) -> String {
    let Op::TerrainSample {
        weights,
        meters_per_tile,
        gutter_fraction,
        ..
    } = op
    else {
        unreachable!("仅为地形采样生成参数")
    };
    format!(
        "terrain_material_position,normalize(terrain_frame.base),terrain_material_dx,terrain_material_dy,{prefix}{weights},{prefix}{meters_per_tile},{}",
        constant(V::Scalar(*gutter_fraction))
    )
}

fn constant(v: V) -> String {
    let bits = |v: f32| format!("bitcast<f32>({}u)", v.to_bits());
    let values: Vec<f32> = match v {
        V::Scalar(x) => return bits(x),
        V::Vec2(x) => x.to_vec(),
        V::Vec3(x) => x.to_vec(),
        V::Vec4(x) => x.to_vec(),
    };
    format!(
        "vec{}<f32>({})",
        values.len(),
        values.into_iter().map(bits).collect::<Vec<_>>().join(",")
    )
}

pub(super) fn arm_arguments(op: &Op, prefix: &str) -> String {
    let Op::TerrainArmSample {
        meters_per_tile,
        gutter_fraction,
        ..
    } = op
    else {
        unreachable!("已验证微高度采样")
    };
    format!("terrain_material_position,normalize(terrain_frame.base),terrain_material_dx,terrain_material_dy,{prefix}{meters_per_tile},{}",constant(V::Scalar(*gutter_fraction)))
}
