//! 一个合并真实GPU合同：StaticUv0 Cook/typed/v3→两实例入口和独立黄金。
use super::*;
use crate::canvas_scene::{
    CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight, EnvironmentMode,
};
use crate::production::*;
use std::sync::Arc;
use xor_asset::importers::model_importer::{
    ModelData, ModelImportLimits, ModelImporter, ModelTextureReference,
};
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe, TextureNormalY};
use xor_gpu::GpuContext;
mod contract;
mod data;
mod direction;
mod fixture;
mod golden;
mod ledgers;
mod material_words;
mod observation;
mod probe;
mod producer;
mod source;
