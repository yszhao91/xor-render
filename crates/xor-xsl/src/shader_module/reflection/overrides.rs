//! override保作者ID/类型与默认资格；不在反射时伪造特化后的布局或工作组尺寸。
use super::*;

pub(super) fn reflect(module: &naga::Module) -> Result<Vec<ShaderModuleOverride>, String> {
    module
        .overrides
        .iter()
        .map(|(_, value)| {
            let naga::TypeInner::Scalar(scalar) = module.types[value.ty].inner else {
                return Err("已验证override不是标量，不能伪造管线常量反射".into());
            };
            Ok(ShaderModuleOverride {
                name: value.name.clone(),
                id: value.id,
                scalar: ShaderScalarType {
                    kind: scalar_kind(scalar.kind),
                    width: scalar.width,
                },
                has_default: value.init.is_some(),
            })
        })
        .collect()
}
