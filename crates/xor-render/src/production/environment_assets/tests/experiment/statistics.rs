//! 固定32样本秩；区间覆盖率依赖独立同分布假设，本机顺序/缓存未证明该假设。
use super::*;

#[derive(Debug, Serialize)]
pub(super) struct Distribution {
    pub n: usize,
    pub raw_values: Vec<f64>,
    pub minimum: f64,
    pub median: f64,
    pub p95_nearest_rank: f64,
    pub maximum: f64,
    pub conditional_median_interval: [f64; 2],
    pub zero_based_interval_indices: [usize; 2],
    pub conditional_binomial_coverage: f64,
}
pub(super) fn distribution(values: &[Option<f64>]) -> Option<Distribution> {
    if values.len() != 32 {
        return None;
    }
    let raw: Vec<_> = values.iter().copied().collect::<Option<Vec<_>>>()?;
    if raw.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut sorted = raw.clone();
    sorted.sort_by(f64::total_cmp);
    Some(Distribution {
        n: 32,
        raw_values: raw,
        minimum: sorted[0],
        median: (sorted[15] + sorted[16]) * 0.5,
        p95_nearest_rank: sorted[30],
        maximum: sorted[31],
        conditional_median_interval: [sorted[9], sorted[22]],
        zero_based_interval_indices: [9, 22],
        conditional_binomial_coverage: 0.9799383929930627,
    })
}
/// 输入保留原相邻AB/BA顺序；每对都换算同一个1−candidate/reference方向。
pub(super) fn paired_values(rows: &[&model::Row], choices: [&str; 2]) -> Option<Vec<Option<f64>>> {
    if rows.len() != 64 {
        return None;
    }
    let mut values = Vec::with_capacity(32);
    for (pair, adjacent) in rows.as_chunks::<2>().0.iter().enumerate() {
        if adjacent.iter().any(|row| row.adjacent_pair != Some(pair)) {
            return None;
        }
        let mut times = [None, None];
        for row in adjacent {
            let index = choices.iter().position(|choice| *choice == row.variant)?;
            if times[index].is_some() {
                return None;
            }
            if row.observation.failure.is_none() {
                times[index] = row
                    .observation
                    .wall_cpu_us
                    .filter(|value| value.is_finite() && *value > 0.0);
            }
        }
        values.push(match times {
            [Some(reference), Some(candidate)] => Some(1.0 - candidate / reference),
            _ => None,
        });
    }
    Some(values)
}

#[test]
fn fixed_n32_ranks_preserve_raw_order_and_do_not_drop_failed_or_slow_values() {
    let values: Vec<_> = (1..=32).rev().map(|value| Some(f64::from(value))).collect();
    let actual = distribution(&values).unwrap();
    assert_eq!(actual.raw_values[0], 32.0);
    assert_eq!(actual.median, 16.5);
    assert_eq!(actual.p95_nearest_rank, 31.0);
    assert_eq!(actual.conditional_median_interval, [10.0, 23.0]);
    let mut broken = values.clone();
    broken[15] = None;
    assert!(distribution(&broken).is_none());
    broken[15] = Some(f64::NAN);
    assert!(distribution(&broken).is_none());
    assert!(distribution(&values[..31]).is_none());
    // ΣC(32,k),k≤9 产生双尾；这里只核对预先冻结秩对应的离散覆盖率。
    let mut term = 1_u64;
    let mut tail = term;
    for k in 1..=9 {
        term = term * (33 - k) / k;
        tail += term;
    }
    let coverage = 1.0 - 2.0 * tail as f64 / 2.0_f64.powi(32);
    assert_eq!(
        actual.conditional_binomial_coverage.to_bits(),
        coverage.to_bits()
    );
}

#[test]
fn abba_pairs_preserve_candidate_direction_and_failed_pair_slot() {
    let mut rows = Vec::new();
    for index in 0..64 {
        let candidate = matches!(index % 4, 1 | 2);
        // 相邻BA半段整体更慢；方向恢复必须仍为candidate/reference=0.8。
        let base = if index % 4 < 2 { 100.0 } else { 120.0 };
        rows.push(model::Row {
            sequence: index,
            suite: "test-paired".into(),
            case: "test".into(),
            input_id: "input".into(),
            variant: if candidate { "B" } else { "A" }.into(),
            warmup: false,
            block: index / 4,
            slot: index % 4,
            adjacent_pair: Some(index / 2),
            observation: model::Observation {
                wall_cpu_us: Some(if candidate { 0.8 * base } else { base }),
                ..Default::default()
            },
        });
    }
    let refs: Vec<_> = rows.iter().collect();
    let actual = paired_values(&refs, ["A", "B"]).unwrap();
    assert_eq!(actual.len(), 32);
    assert!(actual.iter().all(|value| *value == Some(1.0 - 0.8)));
    rows[19].observation.failure = Some("真实合同失败示例".into());
    let refs: Vec<_> = rows.iter().collect();
    let actual = paired_values(&refs, ["A", "B"]).unwrap();
    assert_eq!(actual.len(), 32);
    assert!(actual[9].is_none());
    assert!(actual[8].is_some() && actual[10].is_some());
    assert!(distribution(&actual).is_none());
}
