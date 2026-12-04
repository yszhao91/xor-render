//! 同一Core持有来源元数据、规范布局和真实IR归一，不是Host估算器。
mod arithmetic;
mod attributes;
mod budget;
mod capture;
mod equivalence;
mod errors;
mod logical;
mod normalize;
mod structs;
mod symbols;
mod tokens;

use arithmetic::round_up;
pub(super) use capture::capture;
pub(crate) use capture::{LayoutMetadata, capture_profile};
pub(crate) use equivalence::check_type;
pub(crate) use errors::LayoutError;
pub(crate) use logical::{LayoutPhase, LayoutTable, project};
pub(crate) use normalize::normalize;
