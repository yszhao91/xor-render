//! 公开只读编译产物与反射DTO，不暴露可变Naga IR或拥有GPU状态。
mod resources;
use super::{ShaderModuleLimits, ShaderModuleTarget};
pub use resources::*;
use std::sync::Arc;

/// 目标影响语义身份；limits只约束本次编译，不制造额外程序变种。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShaderModuleOptions {
    pub target: ShaderModuleTarget,
    pub limits: ShaderModuleLimits,
}

/// 已验证的完整可执行Module；只能由共同编译入口构造，不可从wire伪造可信IR。
#[derive(Debug)]
pub struct CompiledShaderModule {
    pub(super) source: Arc<str>,
    pub(super) digest: [u8; 32],
    pub(super) target: ShaderModuleTarget,
    pub(super) reflection: ShaderModuleReflection,
    pub(super) _module: naga::Module,
    pub(super) layout: Arc<super::layout::LayoutMetadata>,
}
impl CompiledShaderModule {
    /// 普通compile保作者原文；显式specialize返回单入口派生WGSL，二者不附Surface ABI。
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn target(&self) -> ShaderModuleTarget {
        self.target
    }
    pub fn reflection(&self) -> &ShaderModuleReflection {
        &self.reflection
    }
    /// 仅逻辑容量/辅助工作回执，不是RSS、驱动物理内存或执行成本。
    pub fn layout_work(&self) -> ShaderModuleLayoutWork {
        self.layout.work()
    }
}

/// 唯一Core布局预处理的冷工作回执；辅助临时IR不存入任何额外程序银行。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShaderModuleLayoutWork {
    pub source_bytes: usize,
    pub source_capacity: usize,
    pub result_capacity_bytes: usize,
    pub ir_items: usize,
    pub probes: usize,
    pub token_count: usize,
    pub token_capacity_bytes: usize,
    pub metadata_capacity_bytes: usize,
    pub names_capacity_bytes: usize,
}

/// 模块资源目录保留全部声明；每entry另列真实可达使用，不能由全局并集替代。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderModuleReflection {
    pub entries: Vec<ShaderModuleEntryPoint>,
    pub resources: Vec<ShaderModuleResource>,
    pub overrides: Vec<ShaderModuleOverride>,
    pub ir_items: usize,
}

/// 所有Naga入口原阶段原样保留；反射存在不表示Host已支持该阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderModuleStage {
    Vertex,
    Fragment,
    Compute,
    Task,
    Mesh,
    RayGeneration,
    Miss,
    AnyHit,
    ClosestHit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderModuleEntryPoint {
    pub name: String,
    pub stage: ShaderModuleStage,
    /// 未特化时的Naga值；存在override的轴不能以此值进行Host额度准入。
    pub workgroup_size: [u32; 3],
    pub workgroup_size_overridable: [bool; 3],
    /// 实际使用的Workgroup变量含未特化尺寸，Host不得按源码默认/0字节准入。
    pub workgroup_storage_overridable: bool,
    /// 每个静态使用变量按roundUp(16,SizeOf)计费；未特化或不能证明WGSL布局时为None。
    /// 真实IR与额度同用Core规范布局；None不能当0，GPU执行仍须另行验收。
    pub workgroup_storage_bytes: Option<u64>,
    pub resources: Vec<ShaderModuleResourceUse>,
    /// 本入口及其helper实际联合采样的资源对；索引属于同一Module资源目录。
    pub sampling_pairs: Vec<ShaderModuleSamplingPair>,
}

/// 来自共同Naga调用闭包，不以资源声明的笛卡尔积猜测过滤要求。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShaderModuleSamplingPair {
    pub texture_resource_index: usize,
    pub sampler_resource_index: usize,
}

/// 真实静态使用包含helper和指针来源闭包；与资源声明的读写权限分别保留。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderModuleResourceUse {
    /// 索引同一ShaderModuleReflection.resources，不是作者身份或物理binding序号。
    pub resource_index: usize,
    pub read: bool,
    pub write: bool,
    pub query: bool,
    pub atomic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderScalarKind {
    Bool,
    Sint,
    Uint,
    Float,
    AbstractInt,
    AbstractFloat,
}

/// 字节宽度沿Naga数值合同，例如f32宽4；bool宽度不代表Host-shareable资格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderScalarType {
    pub kind: ShaderScalarKind,
    pub width: u8,
}

/// 保作者名称及显式ID，不把override与材质实例参数混为一套运行态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderModuleOverride {
    pub name: Option<String>,
    pub id: Option<u16>,
    pub scalar: ShaderScalarType,
    pub has_default: bool,
}
