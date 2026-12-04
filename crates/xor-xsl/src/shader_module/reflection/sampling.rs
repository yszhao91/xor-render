//! 只投影Naga真实调用闭包；Load/Query无sampler，死helper不污染入口。
use super::ShaderModuleSamplingPair;
use naga::{GlobalVariable, Handle};
use std::collections::BTreeMap;

pub(super) fn reflect(
    info: &naga::valid::FunctionInfo,
    resources: &[Handle<GlobalVariable>],
) -> Result<Vec<ShaderModuleSamplingPair>, String> {
    let indices: BTreeMap<_, _> = resources.iter().enumerate().map(|(i, h)| (*h, i)).collect();
    let mut pairs = info
        .sampling_set
        .iter()
        .map(|pair| {
            Ok(ShaderModuleSamplingPair {
                texture_resource_index: *indices
                    .get(&pair.image)
                    .ok_or_else(|| "真实采样纹理不在绑定资源目录".to_string())?,
                sampler_resource_index: *indices
                    .get(&pair.sampler)
                    .ok_or_else(|| "真实采样器不在绑定资源目录".to_string())?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    pairs.sort_unstable();
    pairs.dedup();
    Ok(pairs)
}
