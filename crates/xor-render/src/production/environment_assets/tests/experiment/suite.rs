//! 冻结16组ABBA；相邻BA配对反向还原为同一参考/候选方向，不挑快帧。
use super::*;

pub(super) fn paired(
    run: &mut model::Run,
    suite: &str,
    case: &str,
    input_id: &str,
    choices: [&str; 2],
    mut measure: impl FnMut(&str) -> model::Observation,
) {
    for warmup in [true, false] {
        let blocks = if warmup { 2 } else { 16 };
        for block in 0..blocks {
            for (slot, choice) in [0, 1, 1, 0].into_iter().enumerate() {
                let observation = measure(choices[choice]);
                run.push(model::Row {
                    sequence: 0,
                    suite: suite.into(),
                    case: case.into(),
                    input_id: input_id.into(),
                    variant: choices[choice].into(),
                    warmup,
                    block,
                    slot,
                    adjacent_pair: Some(2 * block + slot / 2),
                    observation,
                });
            }
        }
    }
}
fn singles(
    run: &mut model::Run,
    input: &model::Input,
    suite: &str,
    measure: fn(&model::Input) -> model::Observation,
) {
    for warmup in [true, false] {
        let count = if warmup { 8 } else { 32 };
        for index in 0..count {
            run.push(model::Row {
                sequence: 0,
                suite: suite.into(),
                case: input.report.case.clone(),
                input_id: input.report.qualification.content_id.clone(),
                variant: suite.into(),
                warmup,
                block: index,
                slot: 0,
                adjacent_pair: None,
                observation: measure(input),
            });
        }
    }
}
pub(super) fn typed(input: &model::Input, run: &mut model::Run) {
    let case = &input.report.case;
    let id = &input.report.qualification.content_id;
    for candidate in [
        CpuPreparationVariant::TrustedBulk,
        CpuPreparationVariant::TrustedScalar,
    ] {
        let name = format!("asset-reference-vs-{candidate:?}");
        paired(
            run,
            &name,
            case,
            id,
            ["Reference", &format!("{candidate:?}")],
            |choice| {
                measurement::asset(
                    input,
                    if choice == "Reference" {
                        CpuPreparationVariant::Reference
                    } else {
                        candidate
                    },
                )
            },
        );
    }
    paired(
        run,
        "direct-pack",
        case,
        id,
        ["TrustedScalar", "TrustedBulk"],
        |choice| {
            measurement::pack(
                input,
                if choice == "TrustedScalar" {
                    CpuPreparationVariant::TrustedScalar
                } else {
                    CpuPreparationVariant::TrustedBulk
                },
            )
        },
    );
    singles(run, input, "direct-hash", measurement::hash);
    singles(run, input, "public-constructor", measurement::public);
}
