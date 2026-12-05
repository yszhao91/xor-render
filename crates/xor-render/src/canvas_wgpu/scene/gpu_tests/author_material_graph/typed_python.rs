//! Python源码经真实前端进入Main/Surface；参考直接使用内建材质，不复用前端求值。
use super::*;
use crate::production::{RenderMaterialAsset, RenderMaterialTextures};
mod capacity;
mod context;
mod control;
mod explicit_mips;
mod named_parameters;
mod optics;
mod sampling;
mod slots;
mod support;
