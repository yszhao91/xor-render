//! 真实全局副作用可出现在敏感闭包；只传播依赖，不执行GPU或伪造读回数据。
use super::*;
use naga::Statement as S;

impl<P: Policy> Checker<'_, P> {
    pub(super) fn side_effect(
        &mut self,
        frame: &Frame<'_>,
        statement: &S,
        span: Span,
        mut state: State,
    ) -> Result<Flow> {
        if !self.policy.allow_global_store() {
            return Err((span, "当前Shader语句尚无共同一致性证明".into()));
        }
        match statement {
            S::SubgroupBallot { .. }
            | S::SubgroupGather { .. }
            | S::SubgroupCollectiveOperation { .. } => {
                return Err((
                    span,
                    "当前Shader子组scope一致性分析尚未实现，不能发布该目标程序".into(),
                ));
            }
            S::Atomic {
                pointer,
                fun,
                value,
                result,
            } => {
                self.eval(frame, *pointer, &mut state)?;
                self.eval(frame, *value, &mut state)?;
                if let naga::AtomicFunction::Exchange {
                    compare: Some(compare),
                } = fun
                {
                    self.eval(frame, *compare, &mut state)?;
                }
                if let Some(result) = result {
                    state.values[result.index()] = Some(Value::scalar(true));
                }
            }
            S::ImageStore {
                image,
                coordinate,
                array_index,
                value,
            } => {
                for argument in [Some(*image), Some(*coordinate), *array_index, Some(*value)]
                    .into_iter()
                    .flatten()
                {
                    self.eval(frame, argument, &mut state)?;
                }
            }
            S::ImageAtomic {
                image,
                coordinate,
                array_index,
                value,
                ..
            } => {
                for argument in [Some(*image), Some(*coordinate), *array_index, Some(*value)]
                    .into_iter()
                    .flatten()
                {
                    self.eval(frame, argument, &mut state)?;
                }
            }
            S::WorkGroupUniformLoad { pointer, result } => {
                self.require_uniform(&state, span)?;
                let pointer = self.eval(frame, *pointer, &mut state)?;
                if pointer.pointer.is_none() {
                    return Err((span, "workgroupUniformLoad指针来源无法证明".into()));
                }
                if pointer.any() {
                    return Err((span, "workgroupUniformLoad需要workgroup一致的指针".into()));
                }
                state.values[result.index()] = Some(Value::scalar(false));
            }
            _ => return Err((span, "当前Shader语句尚无共同一致性证明".into())),
        }
        Ok(Flow::normal(state))
    }
}
