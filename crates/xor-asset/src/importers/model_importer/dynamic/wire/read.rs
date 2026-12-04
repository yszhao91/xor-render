//! 仅小图目录有界构造，动画时间和值保持借用直到所有语义/容量通过。
use super::*;
use reader::{float, Reader};
mod clips;
pub(in crate::importers::model_importer) struct BorrowedSampler<'a> {
    pub source: u32,
    pub interpolation: ModelAnimationInterpolation,
    pub shape: u8,
    pub times: &'a [u8],
    pub values: &'a [u8],
}
pub(in crate::importers::model_importer) struct BorrowedClip<'a> {
    pub source: u32,
    pub name: &'a str,
    pub samplers: Vec<BorrowedSampler<'a>>,
    pub channels: Vec<ModelAnimationChannel>,
}
pub(in crate::importers::model_importer) struct DynamicReadPlan<'a> {
    pub scene: ModelDynamicScene,
    pub clips: Vec<BorrowedClip<'a>>,
    pub working: u64,
}
impl DynamicReadPlan<'_> {
    pub fn decode(mut self) -> XorResult<ModelDynamicScene> {
        let mut clips = reader::reserved(self.clips.len())?;
        for clip in self.clips {
            let mut samplers = reader::reserved(clip.samplers.len())?;
            for s in clip.samplers {
                let mut times = reader::reserved(s.times.len() / 4)?;
                times.extend((0..s.times.len() / 4).map(|i| float(s.times, i)));
                let values = if s.shape == 1 {
                    let mut values = reader::reserved(s.values.len() / 4)?;
                    values.extend((0..s.values.len() / 4).map(|i| float(s.values, i)));
                    ModelAnimationValues::Scalars(values)
                } else if s.shape == 3 {
                    let mut values = reader::reserved(s.values.len() / 12)?;
                    values.extend(
                        s.values
                            .as_chunks::<12>()
                            .0
                            .iter()
                            .map(|p| core::array::from_fn(|i| float(p, i))),
                    );
                    ModelAnimationValues::Vec3(values)
                } else {
                    let mut values = reader::reserved(s.values.len() / 16)?;
                    values.extend(
                        s.values
                            .as_chunks::<16>()
                            .0
                            .iter()
                            .map(|p| core::array::from_fn(|i| float(p, i))),
                    );
                    ModelAnimationValues::Vec4(values)
                };
                samplers.push(ModelAnimationSampler {
                    source_index: s.source,
                    interpolation: s.interpolation,
                    times,
                    values,
                });
            }
            clips.push(ModelAnimationClip {
                source_index: clip.source,
                name: clip.name.into(),
                samplers,
                channels: clip.channels,
            });
        }
        self.scene.clips = clips;
        Ok(self.scene)
    }
}
pub(in crate::importers::model_importer) fn plan(
    data: &[u8],
    limits: ModelImportLimits,
) -> XorResult<DynamicReadPlan<'_>> {
    let mut r = Reader { data, offset: 0 };
    let magic = r.take(8)?;
    let morph = magic == MORPH_MAGIC;
    if magic != MAGIC && !morph {
        return Err(XorError::message("动态bank magic错误"));
    }
    let scale = r.f32()?;
    let nodes = r.u32()?;
    let skins = r.u32()?;
    let clips = r.u32()?;
    let mut records = u64::from(nodes) + u64::from(skins) + u64::from(clips);
    if records > u64::from(limits.max_records)
        || data.len() as u64 > limits.max_output_bytes
        || data.len() as u64 > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    // 原wire与图typed同时live；变长记录最低长度也须覆盖，不能空wire诱导巨型reserve。
    if nodes as usize > data.len() / 52
        || skins as usize > data.len() / 8
        || clips as usize > data.len() / 16
    {
        return Err(source::budget_error());
    }
    let graph_guard =
        super::preflight_capacity(data.len() as u64, u64::from(nodes), u64::from(skins))?;
    if graph_guard > limits.max_working_bytes {
        return Err(source::budget_error());
    }
    let mut scene = ModelDynamicScene {
        import_scale: scale,
        nodes: reader::reserved(nodes as usize)?,
        skins: reader::reserved(skins as usize)?,
        clips: Vec::new(),
    };
    for _ in 0..nodes {
        let source_index = r.u32()?;
        let parent = r.u32()?;
        let tag = r.take(4)?;
        let local = match tag {
            [0, 0, 0, 0] => ModelNodeTransform::Matrix(r.matrix()?),
            [1, 0, 0, 0] => ModelNodeTransform::Trs {
                translation: r.floats()?,
                rotation: r.floats()?,
                scale: r.floats()?,
            },
            _ => return Err(XorError::message("动态node tag/reserved错误")),
        };
        scene.nodes.push(ModelDynamicNode {
            morph_weights: Vec::new(),
            source_index,
            parent: if parent == u32::MAX {
                None
            } else {
                Some(parent)
            },
            local,
        });
    }
    if morph {
        for node in &mut scene.nodes {
            let count = r.u32()?;
            if count as usize > MODEL_MORPH_TARGET_LIMIT {
                return Err(source::budget_error());
            }
            let raw = r.array(count, 4)?;
            node.morph_weights = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| f32::from_bits(u32::from_le_bytes(*p)))
                .collect();
        }
    }
    for _ in 0..skins {
        let source_index = r.u32()?;
        let count = r.u32()?;
        records = records
            .checked_add(u64::from(count))
            .ok_or_else(source::budget_error)?;
        if records > u64::from(limits.max_records) || count > 65536 {
            return Err(source::budget_error());
        }
        let joint_bytes = r.array(count, 4)?;
        let matrix_bytes = r.array(count, 128)?;
        let mut matrices = Reader {
            data: matrix_bytes,
            offset: 0,
        };
        let joints = joint_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect();
        let inverse_bind_matrices = (0..count)
            .map(|_| matrices.matrix())
            .collect::<XorResult<_>>()?;
        scene.skins.push(ModelSkin {
            source_index,
            joints,
            inverse_bind_matrices,
        });
    }
    // 完整小图验证共享同权威，零scale允许；大键仍未分配。
    validation::validate(&scene, limits)?;
    let mut output = reader::reserved(clips as usize)?;
    let mut sources = BTreeSet::new();
    let mut working = validation::working_bytes(&scene)?;
    let mut names = 0u64;
    for _ in 0..clips {
        let clip = clips::read(&mut r, &scene, &mut records, limits, morph)?;
        names = names
            .checked_add(clip.name.len() as u64)
            .ok_or_else(source::budget_error)?;
        if names > limits.max_json_bytes {
            return Err(source::budget_error());
        }
        if !sources.insert(clip.source) {
            return Err(XorError::message("clip source重复"));
        }
        working = working
            .checked_add(
                std::mem::size_of::<ModelAnimationClip>() as u64
                    + clip.name.len() as u64
                    + clip.channels.len() as u64 * 12
                    + clip.samplers.len() as u64
                        * std::mem::size_of::<ModelAnimationSampler>() as u64,
            )
            .ok_or_else(source::budget_error)?;
        for s in &clip.samplers {
            working = working
                .checked_add(s.times.len() as u64 + s.values.len() as u64)
                .ok_or_else(source::budget_error)?;
        }
        output.push(clip);
    }
    if r.offset != data.len() || working > limits.max_working_bytes {
        return Err(XorError::message("动态bank尾部或工作容量超额"));
    }
    Ok(DynamicReadPlan {
        scene,
        clips: output,
        working,
    })
}
