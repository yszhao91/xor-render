//! 独立生成精确/非精确typed来源；首构造验证不计入资产准备operation。
use super::*;
use xor_asset::EnvironmentImportContext;

pub(super) fn qualify(payload: &EnvironmentPayload) -> Result<model::Qualification, String> {
    let (reference, _) = RenderEnvironmentAsset::prepare_for_test(
        "e38-experiment",
        "environment",
        38,
        payload.clone(),
        CpuPreparationVariant::Reference,
    )
    .map_err(|e| e.to_string())?;
    let result = model::Qualification::new(&reference);
    // 此参考完整输出只用于计时外固定身份；正式样本从不同时保留多个输出。
    drop(reference);
    Ok(result)
}
pub(super) fn typed(width: u32, height: u32, exact: bool) -> Result<model::Input, String> {
    let generated = Instant::now();
    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or("输入尺寸溢出")?;
    let step = 2.0_f32.powi(-11);
    let values = if exact {
        vec![
            -0.0,
            0.0,
            1.0,
            2.0,
            0.5,
            65504.0,
            2.0_f32.powi(-24),
            2.0_f32.powi(-14),
        ]
    } else {
        vec![
            -0.0,
            0.0,
            2.0_f32.powi(-25),
            1.0 + step,
            1.0 + 3.0 * step,
            f32::from_bits(1),
            60016.0,
            3.0 * 2.0_f32.powi(-25),
        ]
    };
    let mut pixels = Vec::with_capacity(count);
    for index in 0..count {
        pixels.push([
            values[index * 3 % values.len()],
            values[(index * 3 + 1) % values.len()],
            values[(index * 3 + 2) % values.len()],
            1.0,
        ]);
    }
    let source: std::sync::Arc<[[f32; 4]]> = pixels.into();
    let generation_us = model::micros(generated);
    let validation = Instant::now();
    let payload = EnvironmentPayload::from_rgba32f(width, height, source, Default::default())
        .map_err(|e| e.to_string())?;
    let validation_us = model::micros(validation);
    let qualification = qualify(&payload)?;
    if exact
        && qualification.statistics_bits
            != (&EnvironmentQuantization {
                rgb_sample_count: 3 * count as u64,
                nonzero_rgb_samples: payload
                    .rgba32f()
                    .iter()
                    .flat_map(|p| &p[..3])
                    .filter(|v| **v != 0.0)
                    .count() as u64,
                ..Default::default()
            })
                .into()
    {
        return Err("精确case产生非零量化统计".into());
    }
    let context = EnvironmentImportContext::default();
    let report = model::InputReport {
        case: format!(
            "typed-{width}x{height}-{}",
            if exact { "exact" } else { "nonexact" }
        ),
        source: format!(
            "原创循环RGB，alpha=1，values-f32-bits={:?}",
            values.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        ),
        qualification,
        input_generation_cpu_us: Some(generation_us),
        first_payload_validation_cpu_us: Some(validation_us),
        setup_import_io_header_decode_validation_cpu_us: None,
        file_sha256: None,
        file_bytes: None,
        admitted_peak_bytes: context
            .admitted_peak_bytes(width, height, 0)
            .map_err(|e| e.to_string())?,
    };
    Ok(model::Input { payload, report })
}
