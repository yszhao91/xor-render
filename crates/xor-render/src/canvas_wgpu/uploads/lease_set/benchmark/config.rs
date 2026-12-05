//! 可控样本、矩阵与输出；实际编译器和程序身份由运行时元数据确认。

use super::super::workloads::Kind;
use std::{env, path::PathBuf};

pub(super) struct Config {
    pub output: PathBuf,
    pub samples: usize,
    pub target_ns: u64,
    pub sizes: Vec<usize>,
    pub kinds: Vec<Kind>,
    pub thresholds: Vec<usize>,
    pub full_matrix: bool,
}

impl Config {
    pub fn read() -> Self {
        require_release();
        let samples = number("XOR_LEASE_BENCH_SAMPLES", 30);
        assert!((30..=200).contains(&samples), "至少30且至多200个配对样本");
        let sizes = list("XOR_LEASE_BENCH_SIZES", "0,16,32,33,1000,10000,50000")
            .into_iter()
            .map(|v| v.parse::<usize>().expect("sizes 必须为整数"))
            .collect::<Vec<_>>();
        assert!(sizes.iter().all(|&n| n <= 100_000));
        let kinds = list(
            "XOR_LEASE_BENCH_WORKLOADS",
            "read,copy,mixed,aliases,upgrade_forward,upgrade_reverse,upgrade_shuffle,cross_domain",
        )
        .into_iter()
        .map(|v| Kind::parse(&v).expect("未知 workload"))
        .collect();
        let thresholds = list("XOR_LEASE_BENCH_THRESHOLDS", "16,32,64")
            .into_iter()
            .map(|v| v.parse::<usize>().expect("threshold 必须为整数"))
            .collect::<Vec<_>>();
        assert!(thresholds.iter().all(|&n| n <= 128));
        let target_us = number("XOR_LEASE_BENCH_TARGET_US", 2000);
        assert!((100..=100_000).contains(&target_us));
        Self {
            output: env::var_os("XOR_LEASE_BENCH_OUTPUT")
                .expect("必须提供新的证据 JSON 路径")
                .into(),
            samples,
            target_ns: (target_us as u64) * 1000,
            sizes,
            kinds,
            thresholds,
            full_matrix: env::var("XOR_LEASE_BENCH_FULL_MATRIX").is_ok_and(|v| v == "1"),
        }
    }

    /// 默认大集合只测32阈值，五万仅测唯一Read；可显式展开完整矩阵。
    pub fn selected(&self, size: usize, kind: Kind, threshold: usize) -> bool {
        let large_threshold = if self.thresholds.len() == 1 {
            self.thresholds[0]
        } else {
            32
        };
        self.full_matrix
            || (if size > 10_000 {
                kind == Kind::Read && threshold == large_threshold
            } else if size >= 1000 {
                threshold == large_threshold
            } else {
                true
            })
    }
}

fn number(name: &str, fallback: usize) -> usize {
    env::var(name).map_or(fallback, |v| v.parse().expect("benchmark 参数必须为整数"))
}

fn list(name: &str, fallback: &str) -> Vec<String> {
    let value = env::var(name).unwrap_or_else(|_| fallback.to_string());
    let result: Vec<_> = value.split(',').map(|v| v.trim().to_string()).collect();
    assert!(!result.is_empty() && result.iter().all(|v| !v.is_empty()));
    result
}

// Debug库仍须能编译其它CPU/GPU测试；只有实际执行此专项时拒绝错误程序配置。
fn require_release() {
    #[cfg(debug_assertions)]
    panic!("请以 release 程序执行，不能用 debug 数据替代");
}
