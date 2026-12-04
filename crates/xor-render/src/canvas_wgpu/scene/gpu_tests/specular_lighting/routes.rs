//! 四族、独立view与实际照明的集中合同装配。
mod families;
mod lighting;
mod views;
pub(super) use families::storage;
pub(super) use lighting::{attributes, ibl};
