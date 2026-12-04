//! 基础可见表面的真实 consumer；两边同体，不以新增诊断/API 编译失败当 Before。
use super::super::{data_layers, scene_msaa, shared_surface};
use super::*;
use crate::canvas_wgpu::{scene::environment::EnvironmentPipelineFlavor, CanvasRenderError};
use crate::production::{RenderAlphaMode, SceneMsaaMode};

#[path = "required_visible_surface/atomic.rs"]
mod atomic;
#[path = "required_visible_surface/fixture.rs"]
mod fixture;
#[path = "required_visible_surface/images.rs"]
mod images;
#[path = "required_visible_surface/lifecycle.rs"]
mod lifecycle;
#[path = "required_visible_surface/observation.rs"]
mod observation;

#[path = "required_visible_surface/direct_surface.rs"]
mod direct_surface;

#[path = "required_visible_surface/skin.rs"]
mod skin;
#[path = "required_visible_surface/slots.rs"]
mod slots;
