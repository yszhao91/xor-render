//! typed包恢复进入真实production消费者；只新增一个合并GPU合同。
use super::*;
use crate::{canvas::RenderViewCamera, production::*};
use std::sync::Arc;
use xor_gpu::GpuContext;

mod contract;
mod data;
mod fixture;
mod lifetime;
mod observation;
