//! 业务只提供语义导入及全局数据资格；CFG/数据流继续只有一个公共实现。
use super::*;

pub(crate) trait Policy {
    fn call_result(&self, _function: &Function, _arguments: &[Value]) -> Option<Value> {
        None
    }
    fn allow_global_store(&self) -> bool {
        false
    }
    fn global_load_is_varying(&self, _space: naga::AddressSpace) -> bool {
        false
    }
    fn derivative_uniformity_required(&self, _module: &Module, _function: &Function) -> bool {
        true
    }
    fn non_uniform_message(&self) -> &'static str;
    fn budget_message(&self) -> &'static str {
        "Shader一致性分析超过工作预算，无法证明导数控制流合法"
    }
}
