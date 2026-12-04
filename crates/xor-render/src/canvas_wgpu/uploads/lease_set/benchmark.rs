//! 同一优化程序中的真实 ResourceLease CPU 消融；由根会话单独授权运行。

mod config;
mod measure;
mod report;
mod runner;

#[test]
#[ignore = "release 模式真实 CPU 消融，需 XOR_LEASE_BENCH_OUTPUT 独立附件路径"]
fn lease_index_cpu_ablation() {
    runner::run();
}
