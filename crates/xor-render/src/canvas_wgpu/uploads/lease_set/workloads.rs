//! 事件流与独立输入序号真值；五槽别名和升级顺序均可单独测量。

use super::fixtures::Fixture;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Read,
    Copy,
    Mixed,
    Aliases,
    UpgradeForward,
    UpgradeReverse,
    UpgradeShuffle,
    CrossDomain,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Copy => "copy",
            Self::Mixed => "mixed",
            Self::Aliases => "aliases",
            Self::UpgradeForward => "upgrade_forward",
            Self::UpgradeReverse => "upgrade_reverse",
            Self::UpgradeShuffle => "upgrade_shuffle",
            Self::CrossDomain => "cross_domain",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Read,
            Self::Copy,
            Self::Mixed,
            Self::Aliases,
            Self::UpgradeForward,
            Self::UpgradeReverse,
            Self::UpgradeShuffle,
            Self::CrossDomain,
        ]
        .into_iter()
        .find(|kind| kind.name() == value)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Event {
    pub source: usize,
    pub copy: bool,
}

pub(super) struct Workload {
    pub kind: Kind,
    pub fixture: Fixture,
    pub events: Vec<Event>,
    pub expected_copies: Vec<usize>,
    pub expected_reads: Vec<usize>,
}

impl Workload {
    pub fn new(kind: Kind, count: usize) -> Self {
        let fixture = Fixture::new(count, if kind == Kind::CrossDomain { 8 } else { 1 });
        let mut events = Vec::new();
        let mut expected_copies = Vec::new();
        let mut expected_reads = Vec::new();
        for source in 0..count {
            let copy = kind == Kind::Copy || (kind == Kind::Mixed && source.is_multiple_of(2));
            events.push(Event { source, copy });
            if copy {
                expected_copies.push(source);
            } else {
                expected_reads.push(source);
            }
        }
        if kind == Kind::Aliases && count > 0 {
            // 每组五个槽位共享一个尾部资源；最多十万次实际 clone/登记。
            for index in 0..count.saturating_mul(5).min(100_000) {
                events.push(Event {
                    source: count - 1 - ((index / 5) % count.min(5)),
                    copy: false,
                });
            }
        }
        if matches!(
            kind,
            Kind::UpgradeForward | Kind::UpgradeReverse | Kind::UpgradeShuffle
        ) {
            let mut order: Vec<_> = (0..count).collect();
            if kind == Kind::UpgradeReverse {
                order.reverse();
            }
            if kind == Kind::UpgradeShuffle {
                let mut seed = 0x5e35_1ea5_u64;
                for index in (1..count).rev() {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    order.swap(index, (seed as usize) % (index + 1));
                }
            }
            for &source in &order {
                events.push(Event { source, copy: true });
                events.push(Event {
                    source,
                    copy: false,
                }); // Copy 之后的 Read 不能新添 owner。
            }
            expected_copies = order;
            expected_reads.clear();
        }
        Self {
            kind,
            fixture,
            events,
            expected_copies,
            expected_reads,
        }
    }
}
