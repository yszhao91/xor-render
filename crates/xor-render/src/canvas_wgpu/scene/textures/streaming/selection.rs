//! 真实合法尾容量的软目标求解；不预支旧owner/候选退款或改作者过滤语义。
use super::demand::Demand;
use super::*;
pub(super) struct Selected {
    pub first: u32,
    pub pinned: bool,
}
pub(super) fn select(
    sources: &SourceDirectory,
    demands: &HashMap<String, Demand>,
    soft: u64,
) -> (HashMap<String, Selected>, u64, bool) {
    let mut indices = HashMap::new();
    let mut total = 0u64;
    for (key, source) in sources {
        let demand = demands.get(key).copied().unwrap_or(Demand {
            first: u32::MAX,
            pinned: false,
            conservative: false,
        });
        let wanted = if demand.pinned { 0 } else { demand.first };
        let index = source
            .tails
            .iter()
            .rposition(|tail| tail.revision.first_source_mip <= wanted)
            .unwrap_or(0);
        // 无mip过滤资格另在材质原门检查；缺作者0不能伪造为低尾。
        indices.insert(key.clone(), index);
        total = total
            .checked_add(source.tails[index].total_bytes)
            .expect("全部来源逻辑容量已冷检查");
    }
    while total > soft {
        // 降级收益最大者先让出；相等按canonical key固定，避免hash迭代导致振荡。
        let choice = indices
            .iter()
            .filter_map(|(key, &index)| {
                if demands.get(key).is_some_and(|d| d.pinned) {
                    return None;
                }
                let source = &sources[key];
                let next = source.tails.get(index + 1)?;
                Some((
                    key.clone(),
                    source.tails[index].total_bytes - next.total_bytes,
                    index + 1,
                ))
            })
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
        let Some((key, saving, index)) = choice else {
            break;
        };
        total -= saving;
        indices.insert(key, index);
    }
    let result = indices
        .into_iter()
        .map(|(key, index)| {
            let first = sources[&key].tails[index].revision.first_source_mip;
            let pinned = demands.get(&key).is_some_and(|d| d.pinned);
            (key, Selected { first, pinned })
        })
        .collect();
    (result, total, total > soft)
}
pub(super) fn stable_target(
    current: Option<u32>,
    target: u32,
    previous: Option<(u32, u32)>,
    delay: u32,
) -> (u32, (u32, u32)) {
    let count = previous
        .filter(|p| p.0 == target)
        .map_or(1, |p| p.1.saturating_add(1).min(delay));
    let accepted = match current {
        Some(c) if target > c && count < delay => c,
        _ => target,
    };
    (accepted, (target, count))
}
