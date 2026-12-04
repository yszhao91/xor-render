//! 实际Device单Buffer限额、所有消费者及原子版本；只新增本批综合合同。
use super::*;
use crate::production::RenderAssetSnapshot;
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};

mod consumers;
mod data;
mod fixture;
mod lifetime;
mod lod;
pub(super) mod observation;
mod oracle;
mod seed_policy;
pub(super) mod shadow_probe;
