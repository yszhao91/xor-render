//! 指针/原子使用公共Python Module入口；GPU读回由独立Native/CPU oracle验收。
mod evaluation;
mod positive;
mod rejection;
use super::*;
const KERNEL: &str = include_str!("memory/atomic_kernel.xsl");
