//! 真实Scene装配CPU合同；不证明GPU选层或实际建筑收益。
use super::*;
use crate::canvas_wgpu::scene::mesh::ResolvedMeshLods;
use crate::production::{
    MeshLodAssetCatalog, RenderAlphaMode, RenderMeshLodChain, RenderMeshLodLevel, RenderMeshVertex,
    RenderSubmesh,
};

mod bounds;
mod geometry;
mod qualification;
mod support;
use support::*;
