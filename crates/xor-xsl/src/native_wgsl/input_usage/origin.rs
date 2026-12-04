//! 按需回溯Input结构来源；保守合并可达控制流，不声称常量分支/DCE或覆盖次序精确证明。
use super::*;
use std::collections::BTreeSet;
type Local = Handle<naga::LocalVariable>;
// 每帧是caller函数及其真实callsite序号；同helper不同实参不得相互污染。
type Context = Vec<(Function, usize)>;
type Query = (Function, Expr, Path, Context);
type Place = (Function, Local, Path, Context);
type Write = (Path, Function, Expr, Context);

pub(super) struct Origins<'a> {
    module: &'a naga::Module,
    material: Function,
    facts: &'a BTreeMap<Function, Facts>,
    writes: BTreeMap<(Function, Local), Vec<Write>>,
}
impl<'a> Origins<'a> {
    pub(super) fn new(
        module: &'a naga::Module,
        material: Function,
        facts: &'a BTreeMap<Function, Facts>,
    ) -> Self {
        let mut result = Self {
            module,
            material,
            facts,
            writes: BTreeMap::new(),
        };
        for (function, fact) in facts {
            for (pointer, value) in &fact.stores {
                for (owner, local, path, context) in result.places(*function, *pointer) {
                    result
                        .writes
                        .entry((owner, local))
                        .or_default()
                        .push((path, *function, *value, context));
                }
            }
        }
        result
    }

    // 指针参数沿真实callsite回到local；写入来源与读值来源共用同一内存目录。
    fn places(&self, function: Function, expression: Expr) -> Vec<Place> {
        let mut pending = vec![(function, expression, Path::new(), Context::new())];
        let mut seen = BTreeSet::new();
        let mut places = Vec::new();
        while let Some((function, expression, mut path, context)) = pending.pop() {
            if !seen.insert((function, expression, path.clone(), context.clone())) {
                continue;
            }
            match &self.module.functions[function].expressions[expression] {
                E::LocalVariable(local) => places.push((function, *local, path, context)),
                E::AccessIndex { base, index } => {
                    path.insert(0, Some(*index));
                    pending.push((function, *base, path, context));
                }
                E::Access { base, .. } => {
                    path.insert(0, None);
                    pending.push((function, *base, path, context));
                }
                E::FunctionArgument(index) => {
                    for (caller, fact) in self.facts {
                        for (call_index, call) in fact.calls.iter().enumerate() {
                            if call.function == function {
                                let mut frames = vec![(*caller, call_index)];
                                frames.extend(context.clone());
                                pending.push((
                                    *caller,
                                    call.arguments[*index as usize],
                                    path.clone(),
                                    frames,
                                ));
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        places
    }

    pub(super) fn is_input(&self, function: Function, expression: Expr) -> bool {
        let mut pending = vec![(function, expression, Path::new(), Context::new())];
        let mut seen = BTreeSet::new();
        while let Some((function, expression, mut path, context)) = pending.pop() {
            if !seen.insert((function, expression, path.clone(), context.clone())) {
                continue;
            }
            let function_data = &self.module.functions[function];
            match &function_data.expressions[expression] {
                E::FunctionArgument(index) => {
                    if function == self.material && *index == 0 && path.is_empty() {
                        return true;
                    }
                    self.arguments(function, *index, &path, &context, &mut pending);
                }
                E::Load { pointer } => pending.push((function, *pointer, path, context)),
                E::AccessIndex { base, index } => {
                    path.insert(0, Some(*index));
                    pending.push((function, *base, path, context));
                }
                E::Access { base, .. } => {
                    path.insert(0, None);
                    pending.push((function, *base, path, context));
                }
                E::Compose { components, .. } if !path.is_empty() => {
                    let first = path.remove(0);
                    for (index, component) in components.iter().enumerate() {
                        if first.is_none_or(|wanted| wanted as usize == index) {
                            pending.push((function, *component, path.clone(), context.clone()));
                        }
                    }
                }
                E::LocalVariable(local) => {
                    if let Some(init) = function_data.local_variables[*local].init {
                        pending.push((function, init, path.clone(), context.clone()));
                    }
                    for (written, owner, value, frames) in
                        self.writes.get(&(function, *local)).into_iter().flatten()
                    {
                        if written.len() <= path.len()
                            && written.iter().zip(&path).all(|(left, right)| {
                                left.is_none() || right.is_none() || left == right
                            })
                        {
                            let mut call_context = context.clone();
                            call_context.extend(frames.clone());
                            pending.push((
                                *owner,
                                *value,
                                path[written.len()..].to_vec(),
                                call_context,
                            ));
                        }
                    }
                }
                E::CallResult(_) => {
                    self.returns(function, expression, &path, &context, &mut pending)
                }
                E::Select { accept, reject, .. } => {
                    pending.push((function, *accept, path.clone(), context.clone()));
                    pending.push((function, *reject, path, context));
                }
                _ => (),
            }
        }
        false
    }

    fn arguments(
        &self,
        function: Function,
        index: u32,
        path: &Path,
        context: &Context,
        pending: &mut Vec<Query>,
    ) {
        if let Some((caller, call_index)) = context.last() {
            let call = &self.facts[caller].calls[*call_index];
            if call.function == function {
                let mut frames = context.clone();
                frames.pop();
                pending.push((
                    *caller,
                    call.arguments[index as usize],
                    path.clone(),
                    frames,
                ));
                return;
            }
        }
        for (caller, fact) in self.facts {
            for call in &fact.calls {
                if call.function == function {
                    pending.push((
                        *caller,
                        call.arguments[index as usize],
                        path.clone(),
                        context.clone(),
                    ));
                }
            }
        }
    }
    fn returns(
        &self,
        function: Function,
        expression: Expr,
        path: &Path,
        context: &Context,
        pending: &mut Vec<Query>,
    ) {
        for (call_index, call) in self.facts[&function].calls.iter().enumerate() {
            if call.result == Some(expression) {
                for value in &self.facts[&call.function].returns {
                    let mut frames = context.clone();
                    frames.push((function, call_index));
                    pending.push((call.function, *value, path.clone(), frames));
                }
            }
        }
    }
}
