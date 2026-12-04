//! Xor Shading Language的纯语言核心：前端、标准函数、类型、图校验及IR。
//! 不依赖资产、Renderer、ECS或编辑器；文件与GPU事务由对应消费者拥有。
pub mod frontend;
pub mod material_fields;
pub mod material_graph;
pub mod material_program;
pub mod native_wgsl;
pub mod parameter_bindings;
pub mod parameter_interface;
pub mod shader_module;
pub use frontend::{
    GeneratedOrigin, LoweredShader, PythonFrontend, ShaderFrontend, compile_with_frontend,
    compile_xsl,
};
pub use material_fields::{
    MaterialFieldDescriptor, MaterialFieldLocation, MaterialSurfaceField, MaterialSurfaceLocation,
    material_field, material_fields,
};
pub use material_graph::*;
pub use material_program::{
    CompiledMaterialProgram, MaterialProgramArtifact, compile_material_program,
};
pub use native_wgsl::NativeWgslTextureOperation;
pub use parameter_bindings::{
    MAX_SERIALIZED_MATERIAL_PARAMETER_OVERRIDES_BYTES, MaterialParameterBindingError,
    MaterialParameterBindings, MaterialParameterOverride, MaterialParameterOverrides,
};
pub use parameter_interface::{
    MaterialParameterDeclaration, MaterialParameterInterface, MaterialParameterInterfaceError,
    MaterialParameterType, MaterialParameterValue,
};
mod python;
pub use python::{
    MAX_SOURCE_BYTES, XslDiagnostic, XslLanguage, compile_python, compiler_fingerprint,
    source_language, standard_functions,
};
