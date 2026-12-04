//! 敏感闭包只决定entry是否启动分析；启动后按真实顺序分析全部可达调用/写回。
use super::*;
use naga::{AddressSpace, Binding, BuiltIn, Expression as E, Statement as S};

struct ModulePolicy;
impl Policy for ModulePolicy {
    fn allow_global_store(&self) -> bool {
        true
    }
    fn global_load_is_varying(&self, space: AddressSpace) -> bool {
        matches!(space, AddressSpace::Private | AddressSpace::WorkGroup)
            || matches!(space,AddressSpace::Storage {access} if access.contains(naga::StorageAccess::STORE))
    }
    fn non_uniform_message(&self) -> &'static str {
        "同步/导数操作位于非一致控制流；阶段参与者必须共同执行一致性操作"
    }
    fn derivative_uniformity_required(&self, module: &Module, function: &Function) -> bool {
        super::diagnostics::derivative_required(module, function)
    }
    fn budget_message(&self) -> &'static str {
        "Shader一致性分析超过工作预算，无法证明同步控制流合法"
    }
}

pub(crate) fn validate_module(module: &Module) -> Result<()> {
    let mut functions = Vec::with_capacity(module.functions.len());
    for (_, function) in module.functions.iter() {
        functions.push(sensitive(function, &functions));
    }
    for entry in &module.entry_points {
        if !sensitive(&entry.function, &functions) {
            continue;
        }
        let arguments = entry
            .function
            .arguments
            .iter()
            .map(|argument| seed(module, argument.ty, argument.binding.as_ref(), entry.stage))
            .collect::<Result<Vec<_>>>()?;
        validate_entry(module, entry, arguments, &ModulePolicy)?;
    }
    Ok(())
}

fn sensitive(function: &Function, functions: &[bool]) -> bool {
    let mut result = function.expressions.iter().any(|(_, expression)| {
        matches!(
            expression,
            E::Derivative { .. }
                | E::ImageSample {
                    level: naga::SampleLevel::Auto | naga::SampleLevel::Bias(_),
                    ..
                }
        )
    });
    super::super::control_flow::visit(&function.body, |statement| {
        result |= match statement {
            S::ControlBarrier(_) | S::MemoryBarrier(_) | S::WorkGroupUniformLoad { .. } => true,
            S::SubgroupBallot { .. }
            | S::SubgroupGather { .. }
            | S::SubgroupCollectiveOperation { .. } => true,
            S::Call { function, .. } => functions.get(function.index()).copied().unwrap_or(true),
            _ => false,
        };
    });
    result
}

fn seed(
    module: &Module,
    ty: Handle<naga::Type>,
    binding: Option<&Binding>,
    stage: naga::ShaderStage,
) -> Result<Value> {
    if let Some(binding) = binding {
        let varying = match binding {
            Binding::Location { .. } => true,
            Binding::BuiltIn(builtin) => match (stage, builtin) {
                (
                    naga::ShaderStage::Compute,
                    BuiltIn::WorkGroupId | BuiltIn::WorkGroupSize | BuiltIn::NumWorkGroups,
                ) => false,
                (
                    naga::ShaderStage::Compute,
                    BuiltIn::GlobalInvocationId
                    | BuiltIn::LocalInvocationId
                    | BuiltIn::LocalInvocationIndex,
                ) => true,
                (
                    naga::ShaderStage::Vertex | naga::ShaderStage::Fragment,
                    BuiltIn::Position { .. }
                    | BuiltIn::VertexIndex
                    | BuiltIn::InstanceIndex
                    | BuiltIn::FrontFacing
                    | BuiltIn::FragDepth
                    | BuiltIn::SampleIndex
                    | BuiltIn::SampleMask,
                ) => true,
                _ => {
                    return Err((
                        Span::UNDEFINED,
                        "敏感阶段入口的Builtin一致性资格尚未定义".into(),
                    ));
                }
            },
        };
        return Ok(Value::scalar(varying));
    }
    let naga::TypeInner::Struct { members, .. } = &module.types[ty].inner else {
        return Err((Span::UNDEFINED, "敏感阶段入口参数缺少真实IO绑定".into()));
    };
    let mut value = Value::scalar(false);
    for (index, member) in members.iter().enumerate() {
        value.fields.insert(
            index as u32,
            seed(module, member.ty, member.binding.as_ref(), stage)?,
        );
    }
    Ok(value)
}
