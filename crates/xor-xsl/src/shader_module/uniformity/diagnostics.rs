//! 仅导数诊断按真实词法filter链处理，不能关闭工作组同步要求。
use naga::diagnostic_filter::{
    FilterableTriggeringRule, Severity, StandardFilterableTriggeringRule,
};
use naga::{Function, Module};

pub(super) fn derivative_required(module: &Module, function: &Function) -> bool {
    for leaf in [
        function.diagnostic_filter_leaf,
        module.diagnostic_filter_leaf,
    ] {
        let mut next = leaf;
        while let Some(handle) = next {
            let node = &module.diagnostic_filters[handle];
            if node.inner.triggering_rule
                == FilterableTriggeringRule::Standard(
                    StandardFilterableTriggeringRule::DerivativeUniformity,
                )
            {
                return node.inner.new_severity == Severity::Error;
            }
            next = node.parent;
        }
    }
    true
}
