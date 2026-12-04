//! 普通纹理修订沿已有公共资产入口窄COW；一个GPU综合检查目录、混合Delta和寿命。
use super::*;
use crate::production::*;
use std::sync::Arc;
use xor_gpu::GpuContext;
mod budget;
mod contracts;
mod data;
mod fixture;
mod footprint;
mod lifecycle;
mod normal_moments;
mod owners;
mod physical;
use super::data_layers::fixture as io;
