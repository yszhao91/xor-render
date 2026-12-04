//! 大曲线和权重保持借用；全部实际几何交叉门通过才创建typed动画银行。
use super::super::super::io::{Reader, vector};
use super::*;
use crate::production::{RenderMeshAnimation, RenderPrimitiveAnimation};
use std::sync::Arc;
use xor_asset::{ModelDynamicSceneReadPlan, ModelJointBounds, ModelSkinBinding, ModelSkinVertex};

pub(in crate::production::asset_package) struct PrimitivePlan<'a> {
    pub start: u32,
    pub count: u32,
    pub node: u32,
    pub skin: Option<SkinPlan<'a>>,
    pub morph: Option<xor_asset::ModelMorphTargetsReadPlan<'a>>,
}
pub(in crate::production::asset_package) struct SkinPlan<'a> {
    pub skin: u32,
    pub rows: &'a [u8],
    pub bounds: Vec<Option<ModelJointBounds>>,
}
impl SkinPlan<'_> {
    pub fn row(&self, index: usize) -> ModelSkinVertex {
        let bytes = &self.rows[index * 48..(index + 1) * 48];
        ModelSkinVertex {
            joints: core::array::from_fn(|i| {
                u16::from_le_bytes(bytes[i * 2..i * 2 + 2].try_into().unwrap())
            }),
            weights: core::array::from_fn(|i| {
                f32::from_bits(u32::from_le_bytes(
                    bytes[16 + i * 4..20 + i * 4].try_into().unwrap(),
                ))
            }),
        }
    }
}
pub(in crate::production::asset_package) struct AnimationPlan<'a> {
    pub source: ModelDynamicSceneReadPlan<'a>,
    pub primitives: Vec<PrimitivePlan<'a>>,
    pub decoded_bytes: u64,
}
impl<'a> AnimationPlan<'a> {
    pub fn new(data: &'a [u8], limits: Limits) -> Result<Self, Error> {
        let mut reader = Reader::new(data, limits);
        let magic = reader.take(8)?;
        let morph_bank = magic == MORPH_MAGIC;
        if magic != MAGIC && !morph_bank {
            return Err(invalid("magic不匹配"));
        }
        let graph_bytes = usize::try_from(reader.u64()?).map_err(|_| overflow())?;
        let source =
            xor_asset::plan_model_dynamic_scene(reader.take(graph_bytes)?, codec_limits(limits))
                .map_err(invalid)?;
        if !morph_bank && source.has_morph_weights() {
            return Err(invalid("旧动画bank不能携带新权重来源"));
        }
        let mut has_morph_payload = source.has_morph_weights();
        let n = reader.count("动态基元数", limits.max_submesh_records, 13)?;
        if n == 0 {
            return Err(invalid("没有动态基元"));
        }
        let probe = source.probe();
        let mut decoded_bytes = probe
            .decoded_bytes
            .checked_add(
                (n as u64)
                    .checked_mul(std::mem::size_of::<RenderPrimitiveAnimation>() as u64)
                    .ok_or_else(overflow)?,
            )
            .ok_or_else(overflow)?;
        if decoded_bytes > limits.max_decoded_payload_bytes {
            return Err(invalid("动态解码费用超额"));
        }
        let mut primitives = vector(n)?;
        let mut expected = 0u32;
        for _ in 0..n {
            let start = reader.u32()?;
            let count = reader.u32()?;
            let node = reader.u32()?;
            if start != expected || count == 0 || node >= probe.node_count {
                return Err(invalid("顶点区间或同源node非法"));
            }
            expected = start.checked_add(count).ok_or_else(overflow)?;
            let skin = if reader.boolean()? {
                let skin = reader.u32()?;
                let rows = reader.u32()?;
                if rows != count || skin >= probe.skin_count {
                    return Err(invalid("skin行或目录非法"));
                }
                let bytes = (rows as usize).checked_mul(48).ok_or_else(overflow)?;
                let rows = reader.take(bytes)?;
                let count = reader.count("joint支持盒数", 65536, 1)?;
                // 支持盒是有界小目录；大权重银行尚未分配。
                decoded_bytes = decoded_bytes
                    .checked_add(bytes as u64)
                    .and_then(|n| {
                        (count as u64)
                            .checked_mul(std::mem::size_of::<Option<ModelJointBounds>>() as u64)
                            .and_then(|b| n.checked_add(b))
                    })
                    .ok_or_else(overflow)?;
                if decoded_bytes > limits.max_decoded_payload_bytes {
                    return Err(invalid("动态解码费用超额"));
                }
                let mut bounds = vector(count)?;
                for _ in 0..count {
                    bounds.push(if reader.boolean()? {
                        let mut values = [0.; 6];
                        for value in &mut values {
                            *value = reader.f32()?;
                        }
                        let min: [f32; 3] = values[..3].try_into().unwrap();
                        let max: [f32; 3] = values[3..].try_into().unwrap();
                        if values.iter().any(|v| !v.is_finite()) || (0..3).any(|i| min[i] > max[i])
                        {
                            return Err(invalid("joint支持盒非法"));
                        }
                        Some(ModelJointBounds { min, max })
                    } else {
                        None
                    });
                }
                Some(SkinPlan { skin, rows, bounds })
            } else {
                None
            };
            let morph = if morph_bank {
                let bytes = usize::try_from(reader.u64()?).map_err(|_| overflow())?;
                if bytes == 0 {
                    None
                } else {
                    let plan = xor_asset::plan_model_morph_targets(
                        reader.take(bytes)?,
                        codec_limits(limits),
                    )
                    .map_err(invalid)?;
                    if plan.vertex_count() != count as usize {
                        return Err(invalid("morph顶点数量未与真实基元配对"));
                    }
                    decoded_bytes = decoded_bytes
                        .checked_add(plan.decoded_bytes())
                        .ok_or_else(overflow)?;
                    if decoded_bytes > limits.max_decoded_payload_bytes {
                        return Err(invalid("morph联合解码费用超额"));
                    }
                    has_morph_payload = true;
                    Some(plan)
                }
            } else {
                None
            };
            if source.node_morph_target_count(node)
                != Some(morph.as_ref().map_or(0, |p| p.target_count()))
            {
                return Err(invalid("morph target与同源node权重数量不一致"));
            }
            primitives.push(PrimitivePlan {
                start,
                count,
                node,
                skin,
                morph,
            });
        }
        reader.finish()?;
        if morph_bank && !has_morph_payload {
            return Err(invalid("空morph声明应使用原动画bank"));
        }
        if decoded_bytes > limits.max_decoded_payload_bytes {
            return Err(invalid("动态解码费用超额"));
        }
        Ok(Self {
            source,
            primitives,
            decoded_bytes,
        })
    }

    pub fn into_asset(self) -> Result<Arc<RenderMeshAnimation>, Error> {
        let mut primitives = vector(self.primitives.len())?;
        for p in self.primitives {
            let skin = p
                .skin
                .map(|s| -> Result<_, Error> {
                    let mut vertices = vector(s.rows.len() / 48)?;
                    vertices.extend((0..s.rows.len() / 48).map(|i| s.row(i)));
                    Ok(ModelSkinBinding {
                        skin: s.skin,
                        vertices,
                        joint_bounds: s.bounds,
                    })
                })
                .transpose()?;
            primitives.push(RenderPrimitiveAnimation {
                vertex_start: p.start,
                vertex_count: p.count,
                node: p.node,
                morph_targets: p
                    .morph
                    .map(|m| m.into_targets().map_err(invalid))
                    .transpose()?
                    .unwrap_or_default(),
                skin,
            });
        }
        Ok(Arc::new(RenderMeshAnimation {
            source: Arc::new(self.source.into_scene().map_err(invalid)?),
            primitives,
        }))
    }
}
