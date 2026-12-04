//! 同Release程序、同caps/源的预选ABBA；统计收益不能替代原数值验收。
use super::*;

mod bounded_performance;
mod contracts;
mod fixture;
mod runner;
mod sampling;
mod statistics;

#[test]
#[ignore = "真实GPU release：双源/全新与ReadyDFG/on-off各16对ABBA和每Cook32Ready"]
fn cooperative_diffuse_abba_records_complete_cook_ready_and_instrumentation_costs() {
    runner::run();
}
