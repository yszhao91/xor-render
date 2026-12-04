//! 在Emit处读取可变局部的当前值，不能把某个旧Load误当成变量的永久属性。
use super::*;
use naga::{AddressSpace, Expression as E};

impl<P: Policy> Checker<'_, P> {
    pub(super) fn eval(
        &mut self,
        frame: &Frame<'_>,
        expr: Handle<Expression>,
        state: &mut State,
    ) -> Result<Value> {
        if let Some(value) = &state.values[expr.index()] {
            return Ok(value.clone());
        }
        self.tick(Self::expression_span(frame, expr))?;
        let value = self.evaluate(frame, expr, state)?;
        state.values[expr.index()] = Some(value.clone());
        Ok(value)
    }

    pub(super) fn emit(
        &mut self,
        frame: &Frame<'_>,
        expr: Handle<Expression>,
        state: &mut State,
    ) -> Result<()> {
        // 循环下一迭代必须重新执行Emit；函数外层let所捕获的值则不随Store重算。
        state.values[expr.index()] = None;
        self.eval(frame, expr, state)?;
        Ok(())
    }

    fn evaluate(
        &mut self,
        frame: &Frame<'_>,
        expr: Handle<Expression>,
        state: &mut State,
    ) -> Result<Value> {
        let span = Self::expression_span(frame, expr);
        let value = match frame.function.expressions[expr].clone() {
            E::Literal(_) | E::Constant(_) | E::Override(_) | E::ZeroValue(_) => {
                Value::scalar(false)
            }
            E::FunctionArgument(i) => frame.arguments[i as usize].clone(),
            E::LocalVariable(local) => Value::pointer(Root::Local(frame.id, local.index())),
            E::GlobalVariable(global) => {
                let variable = &self.module.global_variables[global];
                if variable.space == AddressSpace::Handle {
                    Value::scalar(false)
                } else {
                    let root = Root::Global(global);
                    let varying = !matches!(
                        variable.space,
                        AddressSpace::Uniform | AddressSpace::Immediate
                    ) && !matches!(variable.space, AddressSpace::Storage { access } if !access.contains(naga::StorageAccess::STORE));
                    state
                        .memory
                        .entry(root.clone())
                        .or_insert_with(|| Value::scalar(varying));
                    Value::pointer(root)
                }
            }
            E::Compose { components, ty } => {
                let mut result = Value::scalar(false);
                for (i, component) in components.into_iter().enumerate() {
                    result
                        .fields
                        .insert(i as u32, self.eval(frame, component, state)?);
                }
                // Vector构造可以混合标量/子向量；不能把构造参数序号当真实分量号。
                if matches!(self.module.types[ty].inner, naga::TypeInner::Vector { .. }) {
                    return Ok(Value::scalar(result.any()));
                }
                result
            }
            E::AccessIndex { base, index } => self.eval(frame, base, state)?.member(Some(index)),
            E::Access { base, index } => {
                let indexed = self.eval(frame, index, state)?;
                let known = match frame.function.expressions[index] {
                    E::Literal(naga::Literal::U32(i)) => Some(i),
                    E::Literal(naga::Literal::I32(i)) => u32::try_from(i).ok(),
                    _ => None,
                };
                let mut result = self.eval(frame, base, state)?.member(known);
                result.taint(indexed.any());
                result
            }
            E::Load { pointer } => {
                let pointer = self.eval(frame, pointer, state)?;
                let place = pointer
                    .pointer
                    .as_ref()
                    .ok_or_else(|| (span, "局部读取指针的来源无法证明".into()))?;
                let mut result = state.load(place);
                result.taint(pointer.varying);
                if let Root::Global(global) = place.root {
                    result.taint(
                        self.policy
                            .global_load_is_varying(self.module.global_variables[global].space),
                    );
                }
                result
            }
            E::Splat { value, .. } => Value::scalar(self.eval(frame, value, state)?.any()),
            E::Swizzle {
                vector,
                size,
                pattern,
            } => {
                let vector = self.eval(frame, vector, state)?;
                let mut result = Value::scalar(false);
                for (i, component) in pattern.iter().enumerate().take(size as usize) {
                    result
                        .fields
                        .insert(i as u32, vector.member(Some(*component as u32)));
                }
                result
            }
            E::Unary { expr, .. } | E::As { expr, .. } | E::Relational { argument: expr, .. } => {
                Value::scalar(self.eval(frame, expr, state)?.any())
            }
            E::Binary { left, right, .. } => Value::scalar(
                self.eval(frame, left, state)?.any() | self.eval(frame, right, state)?.any(),
            ),
            E::Select {
                condition,
                accept,
                reject,
            } => {
                let condition = self.eval(frame, condition, state)?;
                let mut result = self
                    .eval(frame, accept, state)?
                    .join(&self.eval(frame, reject, state)?);
                result.taint(condition.any());
                result
            }
            E::Math {
                arg,
                arg1,
                arg2,
                arg3,
                ..
            } => {
                let mut varying = self.eval(frame, arg, state)?.any();
                for argument in [arg1, arg2, arg3].into_iter().flatten() {
                    varying |= self.eval(frame, argument, state)?.any();
                }
                Value::scalar(varying)
            }
            E::Derivative { expr, .. } => {
                self.require_derivative_uniform(frame, state, span)?;
                self.eval(frame, expr, state)?;
                Value::scalar(true)
            }
            E::ImageSample {
                image,
                sampler,
                coordinate,
                array_index,
                offset,
                level,
                depth_ref,
                ..
            } => {
                if matches!(level, naga::SampleLevel::Auto | naga::SampleLevel::Bias(_)) {
                    self.require_derivative_uniform(frame, state, span)?;
                }
                for argument in [
                    Some(image),
                    Some(sampler),
                    Some(coordinate),
                    array_index,
                    offset,
                    depth_ref,
                ]
                .into_iter()
                .flatten()
                {
                    self.eval(frame, argument, state)?;
                }
                match level {
                    naga::SampleLevel::Exact(a) | naga::SampleLevel::Bias(a) => {
                        self.eval(frame, a, state)?;
                    }
                    naga::SampleLevel::Gradient { x, y } => {
                        self.eval(frame, x, state)?;
                        self.eval(frame, y, state)?;
                    }
                    _ => (),
                }
                Value::scalar(true)
            }
            E::ImageLoad {
                image,
                coordinate,
                array_index,
                sample,
                level,
            } => {
                for argument in [Some(image), Some(coordinate), array_index, sample, level]
                    .into_iter()
                    .flatten()
                {
                    self.eval(frame, argument, state)?;
                }
                Value::scalar(true)
            }
            E::ImageQuery { image, query } => {
                let mut varying = self.eval(frame, image, state)?.any();
                if let naga::ImageQuery::Size { level: Some(level) } = query {
                    varying |= self.eval(frame, level, state)?.any();
                }
                Value::scalar(varying)
            }
            E::ArrayLength(pointer) => Value::scalar(self.eval(frame, pointer, state)?.varying),
            E::CallResult(_) => return Err((span, "调用结果尚未沿Statement::Call发布".into())),
            _ => return Err((span, "当前Shader IR操作尚无共同一致性证明".into())),
        };
        Ok(value)
    }
}
