//! 借用接口与Buffer getter顺序一致；持久BG/cache和实际host读者克隆同一凭证。
use super::InstanceBuffers;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn resource_budget(&self) -> &ResourceBudget {
        match self {
            Self::Attributes { budget, .. } => budget,
            Self::SceneTables(tables) => &tables.budget,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn storage_leases(&self) -> Option<[&ResourceLease; 4]> {
        match self {
            Self::Attributes { .. } => None,
            Self::SceneTables(tables) => Some(tables.storage_leases()),
        }
    }

    /// LOD输入依次为models、references、metadata、bounds，与LodInputBuffers ABI一致。
    pub(in crate::canvas_wgpu::scene) fn lod_input_leases(&self) -> Option<[&ResourceLease; 4]> {
        let Self::SceneTables(tables) = self else {
            return None;
        };
        let [models, _, references, metadata] = tables.storage_leases();
        Some([models, references, metadata, tables.bounds_lease()?])
    }

    pub(in crate::canvas_wgpu::scene) fn material_lease(&self) -> Option<&ResourceLease> {
        match self {
            Self::Attributes { .. } => None,
            Self::SceneTables(tables) => Some(tables.material_lease()),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn bounds_lease(&self) -> Option<&ResourceLease> {
        match self {
            Self::Attributes { .. } => None,
            Self::SceneTables(tables) => tables.bounds_lease(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn attribute_lease(&self) -> Option<&ResourceLease> {
        match self {
            Self::Attributes { lease, .. } => Some(lease),
            Self::SceneTables(_) => None,
        }
    }
}
