//! 实例布局的只读视图、容量与身份重置标记。
use super::InstanceBuffers;

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn material_parameters_for_draw(
        &self,
        draw: u32,
    ) -> Option<super::super::materials::MaterialParameters> {
        match self {
            Self::SceneTables(tables) => tables.material_parameters_for_draw(draw),
            Self::Attributes { .. } => None,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn lod_input_rows(&self) -> [u64; 3] {
        match self {
            Self::Attributes { .. } => [0; 3],
            Self::SceneTables(tables) => tables.lod_input_rows(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn attribute_buffer(&self) -> Option<&wgpu::Buffer> {
        match self {
            Self::Attributes { buffer, .. } => Some(buffer),
            Self::SceneTables(_) => None,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn storage_buffers(&self) -> Option<[&wgpu::Buffer; 4]> {
        match self {
            Self::SceneTables(tables) => Some(tables.buffers()),
            _ => None,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn material_buffer(&self) -> Option<&wgpu::Buffer> {
        match self {
            Self::SceneTables(tables) => Some(tables.material_buffer()),
            _ => None,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn material_memory(&self) -> (u64, u64, u32) {
        match self {
            Self::SceneTables(tables) => (
                tables.material_capacity_bytes(),
                tables.material_used_bytes(),
                tables.active_material_parameters(),
            ),
            _ => (0, 0, 0),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn reset_identity_scope(&mut self) {
        if let Self::SceneTables(tables) = self {
            tables.reset_identity_scope();
        }
    }

    pub(in crate::canvas_wgpu::scene) fn scope_reset_pending(&self) -> bool {
        matches!(self, Self::SceneTables(tables) if tables.scope_reset_pending())
    }

    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        match self {
            Self::Attributes { capacity, .. } => *capacity,
            Self::SceneTables(tables) => tables.gpu_capacity_bytes(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn used_bytes(&self) -> u64 {
        match self {
            Self::Attributes { used, .. } => *used,
            Self::SceneTables(tables) => tables.gpu_used_bytes(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn cpu_table_capacity_bytes(&self) -> u64 {
        match self {
            Self::Attributes { .. } => 0,
            Self::SceneTables(tables) => tables.cpu_table_capacity_bytes(),
        }
    }
}
