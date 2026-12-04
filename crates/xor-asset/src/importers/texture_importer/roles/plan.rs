//! 解码前按实际阶段全活集合取最大值；不把未来成品与已释放工作链相加。
use super::*;
use crate::importers::texture_filter::FilterPlan;
pub(super) fn error(value: impl std::fmt::Display) -> XorError {
    XorError::message(format!("纹理同源用途失败:{value}"))
}
pub(super) fn validate_settings(
    importer: &TextureImporter,
    settings: &TextureImportSettings,
) -> XorResult<()> {
    settings.mip_recipe.validate_srgb(settings.srgb)?;
    settings
        .normal_statistics
        .validate_recipe(settings.mip_recipe, settings.srgb)?;
    match settings.format {
        TextureFormat::Rgba8 => Ok(()),
        TextureFormat::Bc7
            if settings.compression_quality == 80 && importer.bc7_encoder.is_some() =>
        {
            Ok(())
        }
        _ => Err(XorError::message(
            "同源用途要求RGBA8或已配置固定80配方BC7编码器",
        )),
    }
}
pub(super) fn add(a: u64, b: u64) -> XorResult<u64> {
    a.checked_add(b).ok_or_else(|| error("联合容量溢出"))
}
pub(super) fn mul(a: u64, b: u64) -> XorResult<u64> {
    a.checked_mul(b).ok_or_else(|| error("联合容量溢出"))
}
/// 这些值是可证明的逻辑收费上界，第三方decoder/编码器内部RSS不在此承诺。
#[derive(Debug)]
pub(in crate::importers::texture_importer) struct JointPlan {
    source: u64,
    retained: u64,
    decoded: u64,
    wires: u64,
    directories: u64,
    capture: u64,
    build: u64,
    encode: u64,
    typed: u64,
    peak: u64,
}
/// 压缩源在解码时始终存活；仅明确在过滤前 drop 的路径可使用 DecodeOnly。
#[derive(Clone, Copy)]
pub(in crate::importers::texture_importer) enum CompressedSource {
    ThroughBuild(u64),
    DecodeOnly(u64),
}

pub(in crate::importers::texture_importer) fn joint(
    size: [u32; 2],
    native: u64,
    native_rgba8: bool,
    compressed: CompressedSource,
    settings: &[TextureImportSettings],
    retained: u64,
    limits: TextureMipBuildLimits,
) -> XorResult<JointPlan> {
    let rgba = mul(mul(size[0].into(), size[1].into())?, 4)?;
    if size.contains(&0) || settings.is_empty() || native_rgba8 && native != rgba {
        return Err(error("实际decoder尺寸、RGBA8容量或用途目录无效"));
    }
    // image0.25.5 into_rgba8消费RGBA8的原Vec；其他native转换才同时持两图。
    let decoded = if native_rgba8 {
        native
    } else {
        add(native, rgba)?
    };
    if decoded > limits.max_decoded_bytes {
        return Err(error(format!(
            "decoder联合容量超过decoded额度：D={decoded} limit={}",
            limits.max_decoded_bytes
        )));
    }
    let mut wires = 0;
    let mut directories = 0;
    let mut build = 0;
    let mut encode = 0;
    let mut copy = 0;
    for settings in settings {
        let (wire, payload_peak, count) = if settings.mip_recipe == TextureMipRecipe::LegacyBytes {
            super::payload_plan::legacy_plan(size, settings)?
        } else {
            // 单用途builder持自己的RGBA copy，外层共享原RGBA另在下方收费。
            let plan = FilterPlan::new(size, rgba, settings, limits)?;
            (
                plan.wire_bytes,
                plan.working_peak_bytes,
                plan.mip_count() as u64,
            )
        };
        directories = add(
            directories,
            super::payload_plan::typed_directory(settings, count)?,
        )?;
        // 仅前面已生成wire存在，未来用途还没有payload/wire/typed结果。
        let current_build = if settings.format == TextureFormat::Bc7 {
            // 保留原固定编码器作者副本/块/临时结果保守界；不承诺原生库RSS。
            add(payload_peak, mul(wire, 3)?)?
        } else {
            payload_peak
        };
        build = build.max(add(wires, current_build)?);
        // 浮点工作层已Drop，encode只同时持当前payload和它的完整wire。
        encode = encode.max(add(wires, mul(wire, 2)?)?);
        wires = add(wires, wire)?;
        if settings.normal_statistics == TextureNormalStatistics::MomentsV1 {
            // 13 decode的fallible Vec→Arc单面副本不免费；wire界保守覆盖最大单面。
            copy = copy.max(wire);
        }
    }
    let fixed = add(
        add(directories, 4096)?,
        super::payload_plan::extra_role_directory(settings.len())?,
    )?;
    let (source, filter_source) = match compressed {
        CompressedSource::ThroughBuild(bytes) => (bytes, bytes),
        CompressedSource::DecodeOnly(bytes) => (bytes, 0),
    };
    let base = add(retained, source)?;
    let capture = add(base, add(decoded, fixed)?)?;
    // roles 在过滤前已释放捕获 Vec；普通主导入仍按保有压缩源的合同收费。
    let working_base = add(add(retained, filter_source)?, add(rgba, fixed)?)?;
    let build = add(working_base, build)?;
    let encode = add(working_base, encode)?;
    // Core消费返回wire后才decode。全部wire+全部typed+最大单面copy仍保守计入；
    // decoder/共享RGBA/浮点工作链已不存在，不能再叠加它们。
    let typed = add(retained, add(add(mul(wires, 2)?, copy)?, fixed)?)?;
    let peak = capture.max(build).max(encode).max(typed);
    let plan = JointPlan {
        source,
        retained,
        decoded,
        wires,
        directories,
        capture,
        build,
        encode,
        typed,
        peak,
    };
    if peak > limits.max_working_bytes {
        return Err(error(format!(
            "整批primary/roles/wire/decode/工作链超过working额度：S={} R={} D={} wire={} directory={} capture={} build={} encode={} typed={} requested={} limit={}",
            plan.source,
            plan.retained,
            plan.decoded,
            plan.wires,
            plan.directories,
            plan.capture,
            plan.build,
            plan.encode,
            plan.typed,
            plan.peak,
            limits.max_working_bytes
        )));
    }
    Ok(plan)
}

#[cfg(test)]
#[path = "plan/multi_recipe_tests.rs"]
mod multi_recipe_tests;
#[cfg(test)]
#[path = "plan/tests.rs"]
mod tests;
