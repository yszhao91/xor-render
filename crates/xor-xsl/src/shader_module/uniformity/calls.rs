//! 同一个调用/入口执行框架传播真实实参和写回；只由policy适配Surface导入。
use super::*;
impl<P: Policy> Checker<'_, P> {
    pub(super) fn function(
        &mut self,
        handle: Handle<Function>,
        arguments: Vec<Value>,
        state: State,
        span: Span,
    ) -> Result<(Option<State>, Value, bool)> {
        self.tick(span)?;
        if self.stack.len() >= 128 || self.stack.contains(&handle) {
            return Err((span, "Shader一致性分析调用链递归或超过128层".into()));
        }
        let function = &self.module.functions[handle];
        if let Some(value) = self.policy.call_result(function, &arguments) {
            return Ok((Some(state), value, false));
        }
        self.stack.push(handle);
        let result = self.run(function, arguments, state, span);
        self.stack.pop();
        result
    }
    pub(super) fn run(
        &mut self,
        function: &Function,
        arguments: Vec<Value>,
        mut state: State,
        span: Span,
    ) -> Result<(Option<State>, Value, bool)> {
        let saved_values =
            std::mem::replace(&mut state.values, vec![None; function.expressions.len()]);
        let saved_control = state.control.clone();
        self.next_frame = self
            .next_frame
            .checked_add(1)
            .ok_or_else(|| (span, "Shader一致性分析调用帧目录溢出".into()))?;
        let frame = Frame {
            id: self.next_frame,
            function,
            arguments,
        };
        for (local, _) in function.local_variables.iter() {
            state
                .memory
                .insert(Root::Local(frame.id, local.index()), Value::scalar(false));
        }
        for (local, variable) in function.local_variables.iter() {
            if let Some(init) = variable.init {
                let value = self.eval(&frame, init, &mut state)?;
                state
                    .memory
                    .insert(Root::Local(frame.id, local.index()), value);
            }
        }
        let mut flow = self.block(&frame, &function.body, state)?;
        if flow.breaks.is_some() || flow.continues.is_some() {
            return Err((span, "Shader控制流出口离开了所属循环".into()));
        }
        let returned = flow.returned.take();
        let mut result = Value::scalar(false);
        if let Some((returned_state, value)) = returned {
            State::merge(&mut flow.normal, Some(returned_state));
            result = value;
        }
        if let Some(state) = &mut flow.normal {
            state
                .memory
                .retain(|root, _| !matches!(root, Root::Local(id, _) if *id == frame.id));
            state.values = saved_values;
            state.control = saved_control;
        }
        Ok((flow.normal, result, flow.killed))
    }
}
