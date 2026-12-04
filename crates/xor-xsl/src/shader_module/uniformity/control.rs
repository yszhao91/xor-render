//! 结构化控制流与局部写入；显式记录早退、循环出口和callee的discard。
use super::*;
use naga::Statement as S;

impl<P: Policy> Checker<'_, P> {
    pub(super) fn block(
        &mut self,
        frame: &Frame<'_>,
        block: &naga::Block,
        state: State,
    ) -> Result<Flow> {
        let mut result = Flow::normal(state);
        for (statement, span) in block.span_iter() {
            let Some(state) = result.normal.take() else {
                break;
            };
            self.tick(*span)?;
            let mut next = self.statement(frame, statement, *span, state)?;
            // normal由下一语句唯一接管；exits只消费break/continue/return/kill，不需深拷贝。
            result.normal = next.normal.take();
            result.exits(next);
        }
        Ok(result)
    }

    fn statement(
        &mut self,
        frame: &Frame<'_>,
        statement: &S,
        span: Span,
        mut state: State,
    ) -> Result<Flow> {
        // 仅在本次分析存活期间使用语句地址为token；不进入摘要/持久身份。
        let token = (frame.id, statement as *const S as usize);
        let result = match statement {
            S::Emit(range) => {
                for expr in range.clone() {
                    self.emit(frame, expr, &mut state)?;
                }
                Flow::normal(state)
            }
            S::Block(block) => self.block(frame, block, state)?,
            S::If {
                condition,
                accept,
                reject,
            } => {
                let varying = self.eval(frame, *condition, &mut state)?.any();
                if varying {
                    state.control.insert(token);
                }
                let mut a = self.block(frame, accept, state.clone())?;
                let mut b = self.block(frame, reject, state)?;
                let has_exit = a.abrupt() || b.abrupt();
                State::merge(&mut a.normal, b.normal.take());
                if !has_exit && let Some(normal) = &mut a.normal {
                    normal.control.remove(&token);
                }
                a.exits(b);
                a
            }
            S::Switch { selector, cases } => {
                if self.eval(frame, *selector, &mut state)?.any() {
                    state.control.insert(token);
                }
                let mut result = Flow::default();
                let mut fallthrough = None;
                for case in cases {
                    let mut entry = state.clone();
                    if let Some(previous) = fallthrough.take() {
                        entry = entry.join(&previous);
                    }
                    let mut flow = self.block(frame, &case.body, entry)?;
                    State::merge(&mut result.normal, flow.breaks.take());
                    if case.fall_through {
                        fallthrough = flow.normal.take();
                    } else {
                        State::merge(&mut result.normal, flow.normal.take());
                    }
                    result.exits(flow);
                }
                State::merge(&mut result.normal, fallthrough);
                if !result.abrupt()
                    && let Some(normal) = &mut result.normal
                {
                    normal.control.remove(&token);
                }
                result
            }
            S::Loop {
                body,
                continuing,
                break_if,
            } => self.loop_block(frame, body, continuing, *break_if, token, state)?,
            S::Break => Flow {
                breaks: Some(state),
                ..Default::default()
            },
            S::Continue => Flow {
                continues: Some(state),
                ..Default::default()
            },
            S::Return { value } => {
                let mut value = value
                    .map(|expr| self.eval(frame, expr, &mut state))
                    .transpose()?
                    .unwrap_or_else(|| Value::scalar(false));
                value.taint(!state.control.is_empty());
                Flow {
                    returned: Some((state, value)),
                    ..Default::default()
                }
            }
            S::Kill => Flow {
                killed: true,
                ..Default::default()
            },
            S::Store { pointer, value } => {
                let pointer = self.eval(frame, *pointer, &mut state)?;
                let mut value = self.eval(frame, *value, &mut state)?;
                value.taint(!state.control.is_empty() || pointer.varying);
                let place = pointer
                    .pointer
                    .ok_or_else(|| (span, "Shader写入指针的来源无法证明".into()))?;
                if !matches!(place.root, Root::Local(_, _)) && !self.policy.allow_global_store() {
                    return Err((span, "当前表面一致性分析不允许可写全局存储".into()));
                }
                state
                    .memory
                    .get_mut(&place.root)
                    .ok_or_else(|| (span, "Shader局部指针已离开所属调用帧".into()))?
                    .store(&place.path, value);
                Flow::normal(state)
            }
            S::Call {
                function,
                arguments,
                result,
            } => {
                let arguments = arguments
                    .iter()
                    .map(|arg| self.eval(frame, *arg, &mut state))
                    .collect::<Result<Vec<_>>>()?;
                let (mut normal, value, killed) =
                    self.function(*function, arguments, state, span)?;
                if let Some(normal) = &mut normal {
                    if killed {
                        normal.control.insert(token);
                    }
                    if let Some(result) = result {
                        normal.values[result.index()] = Some(value);
                    }
                }
                Flow {
                    normal,
                    killed,
                    ..Default::default()
                }
            }
            S::ControlBarrier(_) | S::MemoryBarrier(_) => {
                self.require_uniform(&state, span)?;
                Flow::normal(state)
            }
            _ => return self.side_effect(frame, statement, span, state),
        };
        Ok(result)
    }
}
