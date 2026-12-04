//! 对循环入口做有限依赖格不动点；不展开循环，也不对作者执行次数作静默截断。
use super::*;
use state::Token;

impl<P: Policy> Checker<'_, P> {
    pub(super) fn loop_block(
        &mut self,
        frame: &Frame<'_>,
        body: &naga::Block,
        continuing: &naga::Block,
        break_if: Option<Handle<Expression>>,
        token: Token,
        entry: State,
    ) -> Result<Flow> {
        let entry_control = entry.control.clone();
        let mut head = entry;
        let mut result = Flow::default();
        loop {
            self.tick(Span::UNDEFINED)?;
            let mut flow = self.block(frame, body, head.clone())?;
            State::merge(&mut result.normal, flow.breaks.take());
            let divergent_exit = flow.killed
                || result
                    .normal
                    .as_ref()
                    .is_some_and(|exit| !exit.control.is_subset(&head.control))
                || flow
                    .returned
                    .as_ref()
                    .is_some_and(|(exit, _)| !exit.control.is_subset(&head.control));
            let mut next = flow.normal.take();
            State::merge(&mut next, flow.continues.take());
            // 没有新增非一致出口时，普通路径和continue均在continuing入口重汇合。
            if !divergent_exit && let Some(next) = &mut next {
                next.control = head.control.clone();
            }
            result.exits(flow);
            let Some(next) = next else {
                break;
            };
            let mut continuation = self.block(frame, continuing, next)?;
            State::merge(&mut result.normal, continuation.breaks.take());
            let mut back = continuation.normal.take();
            State::merge(&mut back, continuation.continues.take());
            result.exits(continuation);
            let Some(mut back) = back else {
                break;
            };
            if let Some(condition) = break_if {
                if self.eval(frame, condition, &mut back)?.any() {
                    back.control.insert(token);
                }
                State::merge(&mut result.normal, Some(back.clone()));
            }
            let joined = head.join(&back);
            // SSA临时不同不是依赖格改变；只有共享可写存储和控制token影响下一迭代。
            if joined.memory == head.memory && joined.control == head.control {
                break;
            }
            head = joined;
        }
        // WGSL正常loop出口在所有存活调用回到Next时重汇合；数据依赖仍保留。
        let varying_return = result
            .returned
            .as_ref()
            .is_some_and(|(state, _)| !state.control.is_subset(&entry_control));
        if !result.killed
            && !varying_return
            && let Some(normal) = &mut result.normal
        {
            normal.control = entry_control;
        }
        Ok(result)
    }
}
