//! 这些是候选单元测试；未接入crate/实际运行前不作为完成证据。
use super::*;
mod codec;
mod identity;
mod names;
mod values;

fn declaration(name: &str, value: MaterialParameterValue) -> MaterialParameterDeclaration {
    MaterialParameterDeclaration::new(name.into(), value).unwrap()
}
fn interface(values: Vec<MaterialParameterDeclaration>) -> MaterialParameterInterface {
    MaterialParameterInterface::new(values).unwrap()
}
