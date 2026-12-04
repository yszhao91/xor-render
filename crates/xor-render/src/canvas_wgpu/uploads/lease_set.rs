//! 小集合沿用线性去重；大集合用非拥有索引，日志始终只接收两组凭证。

#[cfg(test)]
mod baseline;
#[cfg(test)]
mod benchmark;
#[cfg(test)]
mod fixtures;
mod indexed;
#[cfg(test)]
mod lifetime_tests;
mod linear;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workloads;

use state::Slot;
pub(super) use state::{FrameLeaseSet, LeaseBatch, LeaseIndexCache};
