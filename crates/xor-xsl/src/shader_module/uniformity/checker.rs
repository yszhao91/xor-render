//! Stage入口与普通函数进入同一个执行框架，不构造伪material或第二份IR。
use super::*;

pub(super) struct Checker<'a, P: Policy> {
    pub module: &'a Module,
    pub policy: &'a P,
    pub steps: usize,
    pub next_frame: u32,
    pub stack: Vec<Handle<Function>>,
}

pub(crate) fn validate_function<P: Policy>(
    module: &Module,
    function: Handle<Function>,
    arguments: Vec<Value>,
    policy: &P,
) -> Result<()> {
    let mut checker = Checker {
        module,
        policy,
        steps: 0,
        next_frame: 0,
        stack: Vec::new(),
    };
    checker.function(function, arguments, State::empty(), Span::UNDEFINED)?;
    Ok(())
}

pub(crate) fn validate_entry<P: Policy>(
    module: &Module,
    entry: &naga::EntryPoint,
    arguments: Vec<Value>,
    policy: &P,
) -> Result<()> {
    let mut checker = Checker {
        module,
        policy,
        steps: 0,
        next_frame: 0,
        stack: Vec::new(),
    };
    checker.tick(Span::UNDEFINED)?;
    checker.run(&entry.function, arguments, State::empty(), Span::UNDEFINED)?;
    Ok(())
}

impl<P: Policy> Checker<'_, P> {
    pub(super) fn tick(&mut self, span: Span) -> Result<()> {
        self.steps += 1;
        if self.steps > 1_048_576 {
            return Err((span, self.policy.budget_message().into()));
        }
        Ok(())
    }
    pub(super) fn require_uniform(&self, state: &State, span: Span) -> Result<()> {
        if !state.control.is_empty() {
            return Err((span, self.policy.non_uniform_message().into()));
        }
        Ok(())
    }
    pub(super) fn require_derivative_uniform(
        &self,
        frame: &Frame<'_>,
        state: &State,
        span: Span,
    ) -> Result<()> {
        if self
            .policy
            .derivative_uniformity_required(self.module, frame.function)
        {
            self.require_uniform(state, span)?;
        }
        Ok(())
    }
    pub(super) fn expression_span(frame: &Frame<'_>, expr: Handle<Expression>) -> Span {
        frame.function.expressions.get_span(expr)
    }
}
