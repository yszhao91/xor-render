//! 冷HDR运行包沿同Context生产IBL/背景的完整消费，不重新导入或换一套renderer。
use super::*;
use crate::production::{
    decode_render_asset_package, encode_render_asset_package, validate_render_scene_assets,
    RenderAssetPackageLimits, RuntimeRenderOptions,
};
use std::sync::Arc;
use xor_gpu::GpuContext;

mod budget;
mod entries;
mod io;
