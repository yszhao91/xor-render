//! 三前端沿原有效光学Owner；手写内建有效值对照，不调用生产合成器求oracle。
use super::*;
use crate::production::{RenderMaterialSurface, ShadowQuality, SpecularAaMode};
mod cases;
mod fixture;
mod glass;
mod programs;
mod surfaces;
