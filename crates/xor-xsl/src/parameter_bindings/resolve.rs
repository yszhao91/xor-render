//! 唯一覆盖求值：先折叠显式操作，再按当前有效程序验证，最后补默认并生成cell。
use super::{
    MaterialParameterBindingError as Error, MaterialParameterBindings as Bindings,
    MaterialParameterOverride as Operation, MaterialParameterOverrides as Overrides,
    storage::{BindingData, ExplicitValue},
};
use crate::parameter_interface::MaterialParameterInterface;
use std::{collections::BTreeMap, sync::Arc};

impl Bindings {
    /// 领域只选择有效程序与父链；程序切换不能偷偷丢掉仍存在的父显式覆盖。
    pub fn resolve(
        interface: &MaterialParameterInterface,
        parent: Option<&Self>,
        local: &Overrides,
    ) -> Result<Self, Error> {
        let inherited = parent.and_then(|parent| parent.data.as_deref());
        let mut values = BTreeMap::new();
        if let Some(parent) = inherited {
            for entry in &parent.explicit {
                values.insert(entry.name.clone(), entry.value.clone());
            }
        }
        for operation in local.operations() {
            match operation {
                Operation::Set { name, value } => {
                    values.insert(name.clone(), value.clone());
                }
                Operation::Reset { name } => {
                    let removed = values.remove(name.as_ref()).is_some();
                    if !removed && interface.get(name).is_none() {
                        return Err(Error::UnknownParameter {
                            name: name.to_string(),
                        });
                    }
                }
            }
        }
        for (name, value) in &values {
            let declaration = interface.get(name).ok_or_else(|| Error::UnknownParameter {
                name: name.to_string(),
            })?;
            if value.value_type() != declaration.value_type() {
                return Err(Error::TypeMismatch {
                    name: name.to_string(),
                    expected: declaration.value_type(),
                    actual: value.value_type(),
                });
            }
        }
        if interface.declarations().is_empty() && values.is_empty() {
            return Ok(Self::default());
        }
        let cells = interface
            .declarations()
            .iter()
            .map(|declaration| {
                values
                    .get(declaration.name())
                    .unwrap_or(declaration.default_value())
                    .to_cell()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let data = BindingData {
            explicit: values
                .into_iter()
                .map(|(name, value)| ExplicitValue { name, value })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            cells: cells.into_boxed_slice(),
            layout: interface.layout_digest(),
        };
        // 完全相等才共享同一Owner；不以digest/指针或同类型猜测值未改变。
        if inherited == Some(&data) {
            return Ok(parent.expect("存在继承载荷时必有父快照").clone());
        }
        Ok(Self {
            data: Some(Arc::new(data)),
        })
    }
}
