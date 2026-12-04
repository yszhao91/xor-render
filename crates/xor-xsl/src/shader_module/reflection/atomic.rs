//! Naga仅为ImageAtomic置ATOMIC位；Buffer原子效果从真实IR及调用参数来源补齐。
use naga::{Expression as E, Function, Handle, Statement as S};
use std::collections::BTreeSet;

#[derive(Default)]
struct Effects {
    globals: BTreeSet<Handle<naga::GlobalVariable>>,
    arguments: BTreeSet<u32>,
}

/// 函数顺序已由Naga验证，callee先于caller；只保冷反射暂存，不建立第二IR/缓存。
pub(super) fn entries(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
) -> Result<Vec<BTreeSet<Handle<naga::GlobalVariable>>>, String> {
    let mut functions = Vec::with_capacity(module.functions.len());
    for (handle, function) in module.functions.iter() {
        functions.push(analyze(module, function, &info[handle], &functions)?);
    }
    module
        .entry_points
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let effects = analyze(
                module,
                &entry.function,
                info.get_entry_point(index),
                &functions,
            )?;
            if !effects.arguments.is_empty() {
                return Err("阶段入口不能从未绑定的指针参数产生原子资源效果".into());
            }
            Ok(effects.globals)
        })
        .collect()
}

fn analyze(
    module: &naga::Module,
    function: &Function,
    info: &naga::valid::FunctionInfo,
    functions: &[Effects],
) -> Result<Effects, String> {
    let mut effects = Effects::default();
    let mut error = None;
    for (_, expression) in function.expressions.iter() {
        if let E::Load { pointer } = *expression
            && atomic_pointer(module, info, pointer)
        {
            effects.insert(function, pointer)?;
        }
    }
    super::super::control_flow::visit(&function.body, |statement| {
        if error.is_some() {
            return;
        }
        let result = match statement {
            S::Atomic { pointer, .. } => effects.insert(function, *pointer),
            S::Store { pointer, .. } if atomic_pointer(module, info, *pointer) => {
                effects.insert(function, *pointer)
            }
            S::Call {
                function: callee,
                arguments,
                ..
            } => {
                if let Some(callee) = functions.get(callee.index()) {
                    effects.globals.extend(callee.globals.iter().copied());
                    callee.arguments.iter().try_for_each(|index| {
                        let argument = arguments
                            .get(*index as usize)
                            .ok_or("原子调用实参索引与已验证IR不一致")?;
                        effects.insert(function, *argument)
                    })
                } else {
                    Err("原子调用闭包不是已验证的callee顺序".into())
                }
            }
            _ => Ok(()),
        };
        error = result.err();
    });
    error.map_or(Ok(effects), Err)
}

fn atomic_pointer(
    module: &naga::Module,
    info: &naga::valid::FunctionInfo,
    pointer: Handle<E>,
) -> bool {
    matches!(info[pointer].ty.inner_with(&module.types),
        naga::TypeInner::Pointer { base, .. } if matches!(module.types[*base].inner, naga::TypeInner::Atomic(_)))
}

impl Effects {
    fn insert(&mut self, function: &Function, mut pointer: Handle<E>) -> Result<(), String> {
        loop {
            match function.expressions[pointer] {
                E::GlobalVariable(global) => {
                    self.globals.insert(global);
                    return Ok(());
                }
                E::FunctionArgument(index) => {
                    self.arguments.insert(index);
                    return Ok(());
                }
                E::Access { base, .. } | E::AccessIndex { base, .. } => pointer = base,
                E::Load { pointer: base } => pointer = base,
                _ => return Err("已验证原子指针存在尚未解析的真实资源来源".into()),
            }
        }
    }
}
