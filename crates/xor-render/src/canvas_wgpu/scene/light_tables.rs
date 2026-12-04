//! 局部灯的稳定来源顺序、有限数值ABI与持久GPU行表。
mod abi;
mod cache;
pub(super) use abi::{LocalLight, local_lights};
pub(super) use cache::{LightTable, LightTablePlan};
