//! E64真实五槽/UV1与法线basis+不可变旧绑定，独立作者输入参考。
use super::*;
use crate::production::*;
use std::sync::Arc;
use xor_gpu::GpuContext;
mod data;
mod normal;
mod slots;
mod words;
use super::material_samplers::fixture as f;
