//! 可信载荷的实际派生body；预算/原始float身份保留，测试可观察同一执行路径。
#[cfg(not(test))]
use super::quantization;
#[cfg(test)]
use super::test_support::{pack_for_test, CpuPreparationTimings, CpuPreparationVariant};
use super::{identity, EnvironmentAssetError, EnvironmentQuantization};
use std::sync::Arc;
use xor_asset::{EnvironmentImportContext, EnvironmentPayload};

#[derive(Debug)]
pub(super) struct PreparedPayload {
    pub payload: EnvironmentPayload,
    pub rgba16f_le: Arc<[u8]>,
    pub content_id: [u8; 32],
    pub quantization: EnvironmentQuantization,
}

pub(super) fn prepare(
    payload: EnvironmentPayload,
) -> Result<PreparedPayload, EnvironmentAssetError> {
    #[cfg(test)]
    {
        prepare_inner(
            payload,
            CpuPreparationVariant::TrustedBulk,
            false,
            &mut CpuPreparationTimings::default(),
        )
    }
    #[cfg(not(test))]
    {
        prepare_inner(payload)
    }
}

#[cfg(test)]
pub(super) fn prepare_profiled(
    payload: EnvironmentPayload,
    variant: CpuPreparationVariant,
) -> Result<(PreparedPayload, CpuPreparationTimings), EnvironmentAssetError> {
    let mut timings = CpuPreparationTimings::default();
    let prepared = prepare_inner(payload, variant, true, &mut timings)?;
    Ok((prepared, timings))
}

fn prepare_inner(
    payload: EnvironmentPayload,
    #[cfg(test)] variant: CpuPreparationVariant,
    #[cfg(test)] profile: bool,
    #[cfg(test)] timings: &mut CpuPreparationTimings,
) -> Result<PreparedPayload, EnvironmentAssetError> {
    #[cfg(test)]
    if variant == CpuPreparationVariant::Reference {
        let started = profile.then(web_time::Instant::now);
        payload.validate().map_err(EnvironmentAssetError::Payload)?;
        if let Some(started) = started {
            timings.validation_cpu_us = started.elapsed().as_secs_f64() * 1e6;
        }
    }
    // Payload唯一safe发布构造已完整验证且不可变；保留每次派生前的checked额度。
    EnvironmentImportContext::default()
        .admitted_peak_bytes(payload.width(), payload.height(), 0)
        .map_err(EnvironmentAssetError::Payload)?;
    let rgba32f = payload.rgba32f_arc();
    #[cfg(test)]
    let hash_started = profile.then(web_time::Instant::now);
    let content_id = identity::content_id(payload.width(), payload.height(), &rgba32f);
    #[cfg(test)]
    if let Some(started) = hash_started {
        timings.hash_cpu_us = started.elapsed().as_secs_f64() * 1e6;
    }
    #[cfg(test)]
    let pack_started = profile.then(web_time::Instant::now);
    #[cfg(test)]
    let (rgba16f_le, quantization) = pack_for_test(&rgba32f, variant)?;
    #[cfg(not(test))]
    let (rgba16f_le, quantization) = quantization::pack(&rgba32f)?;
    #[cfg(test)]
    if let Some(started) = pack_started {
        timings.pack_cpu_us = started.elapsed().as_secs_f64() * 1e6;
    }
    Ok(PreparedPayload {
        payload,
        rgba16f_le,
        content_id,
        quantization,
    })
}
