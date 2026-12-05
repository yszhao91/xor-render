//! 当前布局和材质缓存的实际descriptor合计，与同账号全活收费分别报告。
use super::InstanceBuffers;
use crate::production::SceneTableBufferMemory;

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn memory(
        &self,
        named_parameter_capacity_bytes: u64,
        material_uniform_capacity_bytes: u64,
        material_sampling_capacity_bytes: u64,
    ) -> SceneTableBufferMemory {
        let mut memory = match self {
            Self::Attributes { buffer, .. } => SceneTableBufferMemory {
                attribute_capacity_bytes: buffer.size(),
                ..Default::default()
            },
            Self::SceneTables(tables) => tables.memory(),
        };
        memory.named_parameter_capacity_bytes = named_parameter_capacity_bytes;
        memory.material_uniform_capacity_bytes = material_uniform_capacity_bytes;
        memory.material_sampling_capacity_bytes = material_sampling_capacity_bytes;
        memory.current_capacity_bytes = memory.named_parameter_capacity_bytes
            + memory.transform_capacity_bytes
            + memory.appearance_capacity_bytes
            + memory.reference_capacity_bytes
            + memory.metadata_capacity_bytes
            + memory.material_parameters_capacity_bytes
            + memory.bounds_capacity_bytes
            + memory.attribute_capacity_bytes
            + memory.material_uniform_capacity_bytes
            + memory.material_sampling_capacity_bytes;
        memory.recorded = true;
        memory.live_capacity_bytes = self.resource_budget().used_bytes();
        memory.retained_capacity_bytes = memory
            .live_capacity_bytes
            .saturating_sub(memory.current_capacity_bytes);
        memory.budget_bytes = self.resource_budget().limit_bytes();
        memory
    }
}
