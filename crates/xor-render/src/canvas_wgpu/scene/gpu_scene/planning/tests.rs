//! 无设备的完整恢复合同测试装配。
use super::super::{MaterialParameters, MaterialSlots, ObjectSlots, buffers::TableBase};
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape};
use crate::canvas_wgpu::scene::mesh::{PrimitiveMeshes, build_scene};
use crate::production::{
    CompiledMaterialLibrary, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
};

use super::super::object_bounds::ObjectBounds;
mod fixtures;
use fixtures::{from_rows, inputs, retained};
mod current;
mod generations;
mod identity;
mod scope_preflight;
