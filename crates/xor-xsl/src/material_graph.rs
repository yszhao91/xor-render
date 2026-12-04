//! 唯一类型化表面图、编辑协议、依赖与编译IR；没有文件、GPU或场景状态。
mod bounded_serde;
mod color_variation;
mod compiler;
pub use color_variation::TerrainColorVariation;
mod editing;
mod operations;
mod outputs;
mod sampling;
pub use sampling::TerrainSampling;
mod types;
pub use crate::MaterialSurfaceField as MaterialGraphOutput;
pub use compiler::{
    compile_material_graph, compile_shared_material_graph, shared_material_graph_program,
};
pub use editing::{MaterialGraphEdit, MaterialGraphInputPort};
pub use operations::{
    MaterialGraphComparison, MaterialGraphMath, MaterialGraphOperation, MaterialGraphParameter,
    MaterialGraphTextureSlot,
};
pub use outputs::MaterialGraphSurfaceOutput;
pub use types::{
    CompiledMaterialGraph, MaterialGraph, MaterialGraphInstruction, MaterialGraphLimits,
    MaterialGraphNode, MaterialGraphOverride, MaterialGraphValue, MaterialGraphValueType,
};
