//! 原生文档的纯类型、源格式和校验；文件、历史与执行仍由原宿主/领域所有者持有。
mod authoring;
mod catalog;
mod source;
mod validation;
pub use authoring::{CadDocumentKind, source_container_kind, source_container_kind_from_reader};
pub use catalog::{FormatInfo, NativeKind, catalog, kind_for_path};
pub use source::{create_source, source_schema, validate_source};
pub use validation::prepare_source_save;
#[cfg(test)]
mod tests;
