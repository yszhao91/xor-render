//! E59实际Count消费者、稳定raw oracle及原额度/取消的少量合并GPU合同。
use super::*;
use crate::production::RenderAssetSnapshot;
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};

mod contracts;
mod data;
mod distance_visibility;
pub(super) mod fixture;
mod history;
mod lifecycle;
mod lifecycle_budget;
mod lifecycle_recovery;
mod lifecycle_support;
mod observation;
mod packed;
mod program_cache;
pub(super) mod route;
mod selection_scope;
