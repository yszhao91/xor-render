//! 生产材质降级准入与真实M1消费者的对象表最后owner合同。
use super::target_budget::support as frame;
use super::*;
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::{
        resource_budget::{ResourceBudget, ResourceLease},
        CanvasRenderError,
    },
    production::{RenderAssetSnapshot, RenderMaterialAsset, SceneTableBufferMemory},
};

mod consumers;
mod fallback;
mod fixture;
mod readers;
mod snapshot;
