//! E50共享Scene的真实四相机消费、隔离后处理和history；不重复旧性能矩阵。
use super::*;
use crate::{canvas::RenderViewCamera, production::RenderAssetSnapshot};
use std::sync::Arc;
use xor_gpu::GpuContext;

mod budget_lifetime;
mod compute;
mod compute_observation;
pub(super) mod fixture;
mod history;
mod post_m1;
mod shadow;
