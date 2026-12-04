//! 端口严格匹配，禁止凭隐式截断让非法作者连线通过。
use super::{
    BTreeMap, MaterialGraphOperation as Op, MaterialGraphSurfaceOutput,
    MaterialGraphValueType as Ty, XorResult, error,
};

pub(crate) fn infer(op: &Op, types: &BTreeMap<u32, Ty>) -> XorResult<Ty> {
    let same = |ids: &[u32]| -> XorResult<Ty> {
        let ty = types[&ids[0]];
        if ids.iter().any(|id| types[id] != ty) {
            return Err(error("算术端口维度不一致"));
        }
        Ok(ty)
    };
    Ok(match op {
        Op::Constant { value } => value.value_type(),
        Op::Parameter { parameter } => parameter.value_type(),
        Op::Uv { .. } => Ty::Vec2,
        Op::TerrainColorVariation {
            color,
            scales_m,
            strengths,
        } => {
            if types[color] != Ty::Vec3
                || types[scales_m] != Ty::Vec2
                || types[strengths] != Ty::Vec2
            {
                return Err(error("地表颜色变化需要Vec3反照率及两组Vec2参数"));
            }
            Ty::Vec3
        }
        Op::TerrainWeights {
            slope,
            height,
            macro_scale,
        } => {
            if types[slope] != Ty::Vec2
                || types[height] != Ty::Vec2
                || types[macro_scale] != Ty::Scalar
            {
                return Err(error("地表权重需要Vec2斜坡/高度及Scalar米制宏观尺度"));
            }
            Ty::Vec3
        }
        Op::TerrainSample {
            weights,
            meters_per_tile,
            ..
        } => {
            if types[weights] != Ty::Vec3 || types[meters_per_tile] != Ty::Vec3 {
                return Err(error("地表采样需要Vec3权重及三层米制重复尺寸"));
            }
            Ty::Vec3
        }
        Op::TerrainArmSample {
            meters_per_tile, ..
        } => {
            if types[meters_per_tile] != Ty::Vec3 {
                return Err(error("ARM层采样需要Vec3米制重复尺寸"));
            }
            Ty::Vec4
        }
        Op::TerrainHeightWeights {
            weights,
            arm_samples,
            strength,
            transition,
        } => {
            if types[weights] != Ty::Vec3
                || arm_samples.iter().any(|id| types[id] != Ty::Vec4)
                || types[strength] != Ty::Scalar
                || types[transition] != Ty::Scalar
            {
                return Err(error("微高度权重需要Vec3权重/三个ARM Vec4/Scalar强度过渡"));
            }
            Ty::Vec3
        }
        Op::TerrainArmBlend {
            weights,
            arm_samples,
        } => {
            if types[weights] != Ty::Vec3 || arm_samples.iter().any(|id| types[id] != Ty::Vec4) {
                return Err(error("ARM融合需要Vec3微高度权重及三个ARM Vec4"));
            }
            Ty::Vec3
        }
        Op::Sample { uv, .. } => {
            if uv.is_some_and(|id| types[&id] != Ty::Vec2) {
                return Err(error("Sample坐标必须Vec2"));
            }
            Ty::Vec4
        }
        Op::Add { a, b } | Op::Subtract { a, b } | Op::Multiply { a, b } | Op::Divide { a, b } => {
            same(&[*a, *b])?
        }
        Op::Dot { a, b } => {
            if same(&[*a, *b])? == Ty::Scalar {
                return Err(error("Dot需要同维向量"));
            }
            Ty::Scalar
        }
        Op::Math { function, input } => {
            use super::super::MaterialGraphMath as M;
            let ty = types[input];
            if matches!(function, M::Normalize | M::Length) && ty == Ty::Scalar {
                return Err(error("Length/Normalize需要向量"));
            }
            if *function == M::Length {
                Ty::Scalar
            } else {
                ty
            }
        }
        Op::CompareMask { a, b, .. } => {
            if same(&[*a, *b])? != Ty::Scalar {
                return Err(error("比较掩码的两个输入必须是Scalar"));
            }
            Ty::Scalar
        }
        Op::Select {
            mask,
            accept,
            reject,
        } => {
            if types[mask] != Ty::Scalar {
                return Err(error("Select掩码必须是Scalar"));
            }
            same(&[*accept, *reject])?
        }
        Op::Mix { a, b, factor } => {
            if types[factor] != Ty::Scalar {
                return Err(error("Mix factor必须Scalar"));
            }
            same(&[*a, *b])?
        }
        Op::Clamp {
            value,
            minimum,
            maximum,
        } => same(&[*value, *minimum, *maximum])?,
        Op::Swizzle { input, components } => {
            if components
                .iter()
                .any(|c| usize::from(*c) >= types[input].width())
            {
                return Err(error("Swizzle通道越界"));
            }
            match components.len() {
                1 => Ty::Scalar,
                2 => Ty::Vec2,
                3 => Ty::Vec3,
                4 => Ty::Vec4,
                _ => return Err(error("Swizzle维度非法")),
            }
        }
        Op::Splat { input, width } => {
            if types[input] != Ty::Scalar {
                return Err(error("Splat输入必须Scalar"));
            }
            match width {
                2 => Ty::Vec2,
                3 => Ty::Vec3,
                4 => Ty::Vec4,
                _ => return Err(error("Splat仅可扩维到2–4")),
            }
        }
    })
}

pub(super) fn outputs(
    output: &MaterialGraphSurfaceOutput,
    types: &BTreeMap<u32, Ty>,
) -> XorResult<()> {
    for (field, id) in output.nodes() {
        let expected =
            Ty::from_material_type(field.descriptor().surface.unwrap().location.value_type);
        if let Some(id) = id
            && types.get(&id) != Some(&expected)
        {
            return Err(error("SurfaceOutput引用不存在或类型不匹配"));
        }
    }
    Ok(())
}
