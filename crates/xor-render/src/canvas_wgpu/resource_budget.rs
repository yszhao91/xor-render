//! GPU资源的逻辑容量凭证；各生产预算域分别准入、共享帧拥有合同。
//!
//! 不持有GPU句柄，不代表驱动分配或真实显存驻留；保留凭证的命令也保留收费。
mod account;
mod identity;
mod lease;
mod reservation;
#[cfg(test)]
mod tests;

pub(super) use account::{ResourceBudget, ResourceBudgetError};
pub(super) use identity::AllocationIdentity;
pub(super) use lease::ResourceLease;
pub(super) use reservation::ResourceReservation;
