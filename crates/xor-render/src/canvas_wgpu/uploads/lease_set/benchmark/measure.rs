//! 同样 owned API 与 Arc clone/drop；登记、收尾、拥有者释放均计入总耗时。

use super::super::{baseline::LinearBaseline, workloads::Workload, FrameLeaseSet, LeaseIndexCache};
use std::hint::black_box;
use web_time::Instant;

#[derive(Clone, Copy)]
pub(super) enum Arm {
    Linear,
    Indexed { threshold: usize, warm: bool },
}

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub registration_ns: u64,
    pub finish_ns: u64,
    pub owner_drop_ns: u64,
    pub total_ns: u64,
    pub iterations: usize,
    pub index_capacity: usize,
    pub cached_capacity: usize,
    pub copies_capacity: usize,
    pub reads_capacity: usize,
}

fn ns(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_nanos()).unwrap()
}

pub(super) fn verify(workload: &Workload, threshold: usize) {
    let mut baseline = LinearBaseline::default();
    let mut candidate = FrameLeaseSet::with_threshold(None, threshold);
    for event in &workload.events {
        let lease = &workload.fixture.leases[event.source];
        if event.copy {
            baseline.retain_copy(lease.clone());
            candidate.retain_copy(lease.clone());
        } else {
            baseline.retain_read(lease.clone());
            candidate.retain_read(lease.clone());
        }
    }
    let (copies, reads) = baseline.take_for_finish();
    let batch = candidate.take_for_finish();
    for actual in [&copies, &batch.copies] {
        workload.fixture.verify(actual, &workload.expected_copies);
    }
    for actual in [&reads, &batch.reads] {
        workload.fixture.verify(actual, &workload.expected_reads);
    }
    assert_eq!(candidate.len(), 0);
    assert!(batch
        .cache
        .as_ref()
        .is_none_or(|cache| cache.map.is_empty()));
}

pub(super) fn run(
    arm: Arm,
    workload: &Workload,
    iterations: usize,
    cache: &mut Option<LeaseIndexCache>,
) -> Sample {
    let mut result = Sample {
        registration_ns: 0,
        finish_ns: 0,
        owner_drop_ns: 0,
        total_ns: 0,
        iterations,
        index_capacity: 0,
        cached_capacity: 0,
        copies_capacity: 0,
        reads_capacity: 0,
    };
    for _ in 0..iterations {
        let total_start = Instant::now();
        let start = Instant::now();
        let (copies, reads) = match arm {
            Arm::Linear => {
                let mut set = LinearBaseline::default();
                for event in black_box(&workload.events) {
                    let lease = black_box(&workload.fixture.leases[event.source]).clone();
                    if event.copy {
                        set.retain_copy(lease);
                    } else {
                        set.retain_read(lease);
                    }
                }
                result.registration_ns += ns(start);
                let finish_start = Instant::now();
                let parts = set.take_for_finish();
                black_box((&parts.0, &parts.1));
                drop(set);
                result.finish_ns += ns(finish_start);
                parts
            }
            Arm::Indexed { threshold, warm } => {
                let mut set = FrameLeaseSet::with_threshold(
                    if warm { cache.take() } else { None },
                    threshold,
                );
                for event in black_box(&workload.events) {
                    let lease = black_box(&workload.fixture.leases[event.source]).clone();
                    if event.copy {
                        set.retain_copy(lease);
                    } else {
                        set.retain_read(lease);
                    }
                }
                result.index_capacity = result.index_capacity.max(set.index_capacity());
                result.registration_ns += ns(start);
                let finish_start = Instant::now();
                let batch = set.take_for_finish();
                black_box((&batch.copies, &batch.reads));
                if warm {
                    *cache = batch.cache;
                } else {
                    drop(batch.cache);
                }
                result.cached_capacity = result
                    .cached_capacity
                    .max(cache.as_ref().map_or(0, |v| v.map.capacity()));
                drop(set);
                result.finish_ns += ns(finish_start);
                (batch.copies, batch.reads)
            }
        };
        result.copies_capacity = result.copies_capacity.max(copies.capacity());
        result.reads_capacity = result.reads_capacity.max(reads.capacity());
        let drop_start = Instant::now();
        drop(black_box((copies, reads)));
        result.owner_drop_ns += ns(drop_start);
        result.total_ns += ns(total_start);
    }
    result
}
