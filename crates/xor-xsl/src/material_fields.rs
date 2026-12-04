//! 原始参数与有效表面输出的唯一字段目录；不拥有材质实例、资源或BSDF。
mod catalog;
#[cfg(test)]
mod tests;
mod types;
pub use types::{
    MaterialFieldDescriptor, MaterialFieldLocation, MaterialSurfaceField, MaterialSurfaceLocation,
};

/// 只读规范目录；位置属于函数值ABI，不是实际GPU材质银行的offset。
pub fn material_fields() -> &'static [MaterialFieldDescriptor] {
    &catalog::FIELDS
}
/// 作者名称按原字节查找；参数与输出是否存在须检查各自角色。
pub fn material_field(name: &str) -> Option<&'static MaterialFieldDescriptor> {
    material_fields().iter().find(|field| field.name == name)
}
