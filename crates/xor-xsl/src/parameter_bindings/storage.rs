//! 空绑定无分配；非空绑定是不可变共享快照，父链和候选克隆不复制cell或覆盖表。
use crate::parameter_interface::MaterialParameterValue;
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ExplicitValue {
    pub name: Box<str>,
    pub value: MaterialParameterValue,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct BindingData {
    pub explicit: Box<[ExplicitValue]>,
    pub cells: Box<[[u32; 4]]>,
    pub layout: [u8; 32],
}

/// 派生参数值，不拥有文件/父材质/程序或GPU；默认值与显式覆盖的来源不混为一谈。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialParameterBindings {
    pub(super) data: Option<Arc<BindingData>>,
}

impl MaterialParameterBindings {
    /// 顺序仅属于当前规范接口；没有固定32项的隐含尾部。
    pub fn cells(&self) -> &[[u32; 4]] {
        self.data.as_ref().map_or(&[], |data| &data.cells)
    }
    /// 只观察原求值结果中的显式覆盖；即使数值等于默认也保留覆盖事实。
    pub fn has_explicit_value(&self, name: &str) -> bool {
        self.data.as_ref().is_some_and(|data| {
            data.explicit
                .binary_search_by(|entry| entry.name.as_ref().cmp(name))
                .is_ok()
        })
    }
    /// 零为无参数合同；非空目录使用完整布局摘要，GPU截断token不能代替它。
    pub fn layout_digest(&self) -> [u8; 32] {
        self.data.as_ref().map_or([0; 32], |data| data.layout)
    }
    /// 只作当前进程存活分配的预算去重，不是持久作者ID或Shader索引。
    pub fn allocation_key(&self) -> Option<usize> {
        self.data.as_ref().map(|data| Arc::as_ptr(data) as usize)
    }
    /// 共享快照的出线载荷逻辑费用；外层指针、分配器开销和真实RSS不在此冒算。
    pub fn logical_bytes(&self) -> usize {
        self.data.as_ref().map_or(0, |data| {
            2 * std::mem::size_of::<usize>()
                + std::mem::size_of::<BindingData>()
                + std::mem::size_of_val(data.explicit.as_ref())
                + std::mem::size_of_val(data.cells.as_ref())
                + data
                    .explicit
                    .iter()
                    .map(|entry| entry.name.len())
                    .sum::<usize>()
        })
    }
}
