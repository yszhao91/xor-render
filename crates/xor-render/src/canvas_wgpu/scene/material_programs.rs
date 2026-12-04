//! 作者表面程序的冷目录、真实WGSL生成与PSO数量票据；不拥有第二材质来源。
mod directory;
mod mesh;
mod owner;
mod source;
#[cfg(feature = "gpu-diagnostics")]
pub(in crate::canvas_wgpu::scene) use source::probe::shader_one as material_probe_shader;

pub(in crate::canvas_wgpu) use directory::AuthorProgramDirectory;
pub(in crate::canvas_wgpu::scene) use mesh::AuthorMeshPrograms;
pub(in crate::canvas_wgpu) use mesh::{AuthorRasterRole, AuthorSceneDemand, AuthorVariantKey};
pub(in crate::canvas_wgpu) use owner::{AuthorProgramOwner, ProgramCapacityLease, ProgramCounter};
pub(in crate::canvas_wgpu::scene) use source::append_sampling_bindings;
pub(in crate::canvas_wgpu::scene) use source::{
    generate_controlled_one, generate_one, mask_source, program_affects_surface, program_has_mask,
    ProgramConsumer, ProgramShaderPatch, ProgramShaderSource,
};

#[cfg(test)]
mod tests;
