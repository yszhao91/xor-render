//! Direct按需真实GPU合同；原Owner/原Context/原提交读回，不替换渲染算法。
use super::{fixture as visible_fixture, observation as visible_observation, *};
use crate::canvas_scene::{CanvasGizmoMode, EnvironmentMode};
use crate::canvas_wgpu::scene::pipeline::raster::SurfacePipelines;

#[path = "direct_surface/atomic.rs"]
mod atomic;
#[path = "direct_surface/empty_skin.rs"]
mod empty_skin;
#[path = "direct_surface/fixture.rs"]
mod fixture;
#[path = "direct_surface/lifecycle.rs"]
mod lifecycle;
#[path = "direct_surface/observation.rs"]
mod observation;
#[path = "direct_surface/slots.rs"]
mod slots;
