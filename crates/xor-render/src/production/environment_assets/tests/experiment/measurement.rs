//! 每次计时在完整实际函数返回处停止；随后核对/释放，不把验证SHA和drop算入收益。
use super::*;

pub(super) fn asset(input: &model::Input, variant: CpuPreparationVariant) -> model::Observation {
    let payload = input.payload.clone();
    let started = Instant::now();
    let result = RenderEnvironmentAsset::prepare_for_test(
        "e38-experiment",
        "environment",
        38,
        black_box(payload),
        variant,
    );
    let elapsed = model::micros(started);
    match result {
        Ok((asset, timings)) => {
            let failure = input.report.qualification.asset(&asset).err().or_else(|| {
                (asset.rgba32f().as_ptr() != input.payload.rgba32f().as_ptr())
                    .then(|| "可信来源Arc被额外复制".into())
            });
            drop(asset);
            model::Observation {
                wall_cpu_us: Some(elapsed),
                profiled: Some(timings),
                failure,
                ..Default::default()
            }
        }
        Err(error) => model::Observation {
            wall_cpu_us: Some(elapsed),
            failure: Some(error.to_string()),
            ..Default::default()
        },
    }
}
pub(super) fn public(input: &model::Input) -> model::Observation {
    let payload = input.payload.clone();
    let started = Instant::now();
    let result = RenderEnvironmentAsset::from_payload(
        "e38-experiment",
        "environment",
        38,
        black_box(payload),
    );
    let elapsed = model::micros(started);
    let failure = match result {
        Ok(asset) => {
            let failure = input.report.qualification.asset(&asset).err();
            drop(asset);
            failure
        }
        Err(error) => Some(error.to_string()),
    };
    model::Observation {
        wall_cpu_us: Some(elapsed),
        failure,
        ..Default::default()
    }
}
pub(super) fn pack(input: &model::Input, variant: CpuPreparationVariant) -> model::Observation {
    let started = Instant::now();
    let result = pack_for_test(black_box(input.payload.rgba32f()), variant);
    let elapsed = model::micros(started);
    let failure = match result {
        Ok((bytes, stats)) => {
            let failure = input.report.qualification.pack(&bytes, &stats).err();
            drop(bytes);
            failure
        }
        Err(error) => Some(error.to_string()),
    };
    model::Observation {
        wall_cpu_us: Some(elapsed),
        failure,
        ..Default::default()
    }
}
pub(super) fn hash(input: &model::Input) -> model::Observation {
    let started = Instant::now();
    let actual = black_box(content_id(
        input.payload.width(),
        input.payload.height(),
        black_box(input.payload.rgba32f()),
    ));
    let elapsed = model::micros(started);
    let failure = (model::hex(&actual) != input.report.qualification.content_id)
        .then(|| "直接SHA与源规范身份不同".into());
    model::Observation {
        wall_cpu_us: Some(elapsed),
        failure,
        ..Default::default()
    }
}
