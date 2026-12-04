//! 精确预定病例/ABBA元数据；不能仅靠总数把遗漏或重复输入误报成完成。
use super::*;
use std::collections::{BTreeSet, HashSet};
pub(super) struct Group {
    pub suite: String,
    pub case: String,
    pub choices: Vec<&'static str>,
}
pub(super) fn groups() -> Vec<Group> {
    let mut groups = Vec::new();
    for (width, height) in [(1024, 512), (4096, 2048)] {
        for exact in ["exact", "nonexact"] {
            let case = format!("typed-{width}x{height}-{exact}");
            for (suite, choices) in [
                (
                    "asset-reference-vs-TrustedBulk",
                    vec!["Reference", "TrustedBulk"],
                ),
                (
                    "asset-reference-vs-TrustedScalar",
                    vec!["Reference", "TrustedScalar"],
                ),
                ("direct-pack", vec!["TrustedScalar", "TrustedBulk"]),
                ("direct-hash", vec!["direct-hash"]),
                ("public-constructor", vec!["public-constructor"]),
            ] {
                groups.push(Group {
                    suite: suite.into(),
                    case: case.clone(),
                    choices,
                });
            }
        }
    }
    for (width, height) in [(1024, 512), (4096, 2048)] {
        groups.push(Group {
            suite: "real-importer-chain".into(),
            case: format!("importer-{width}x{height}-direction-gray"),
            choices: vec!["Reference", "PublicCurrent"],
        });
    }
    groups
}
pub(super) fn rows_valid(
    rows: &[&model::Row],
    group: &Group,
    warmup: bool,
    id: Option<&str>,
) -> bool {
    let paired = group.choices.len() == 2;
    let expected = if warmup {
        8
    } else if paired {
        64
    } else {
        32
    };
    rows.len() == expected
        && rows.iter().enumerate().all(|(index, row)| {
            let (block, slot, choice, pair) = if paired {
                (
                    index / 4,
                    index % 4,
                    [0, 1, 1, 0][index % 4],
                    Some(index / 2),
                )
            } else {
                (index, 0, 0, None)
            };
            row.block == block
                && row.slot == slot
                && row.adjacent_pair == pair
                && row.variant == group.choices[choice]
                && row.warmup == warmup
                && Some(row.input_id.as_str()) == id
                && row.observation.failure.is_none()
                && row
                    .observation
                    .wall_cpu_us
                    .is_some_and(|value| value.is_finite() && value > 0.0)
        })
}
pub(super) fn complete(run: &model::Run) -> bool {
    let all: Vec<_> = run.samples.iter().chain(&run.warmup).collect();
    let sequence: HashSet<_> = all.iter().map(|row| row.sequence).collect();
    let keys: BTreeSet<_> = all
        .iter()
        .map(|row| (row.suite.as_str(), row.case.as_str()))
        .collect();
    let groups = groups();
    let expected: BTreeSet<_> = groups
        .iter()
        .map(|group| (group.suite.as_str(), group.case.as_str()))
        .collect();
    let input_cases: HashSet<_> = run.inputs.iter().map(|input| input.case.as_str()).collect();
    run.setup_errors.is_empty()
        && run.samples.len() == 1152
        && run.warmup.len() == 176
        && run.inputs.len() == 6
        && input_cases.len() == 6
        && keys == expected
        && sequence.len() == 1328
        && (0..1328).all(|index| sequence.contains(&index))
        && groups.iter().all(|group| {
            let id = run
                .inputs
                .iter()
                .find(|input| input.case == group.case)
                .map(|input| input.qualification.content_id.as_str());
            [&run.samples, &run.warmup]
                .into_iter()
                .enumerate()
                .all(|(index, source)| {
                    let rows: Vec<_> = source
                        .iter()
                        .filter(|row| row.suite == group.suite && row.case == group.case)
                        .collect();
                    rows_valid(&rows, group, index == 1, id)
                })
        })
}
