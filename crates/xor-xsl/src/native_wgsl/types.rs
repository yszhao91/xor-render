//! 原生程序只读结果与显式准入配置；不暴露Naga第三方类型或未经验证IR构造器。
use std::sync::Arc;

/// 编译工作形状上限，不等于进程峰值、GPU循环次数或实际执行时间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeWgslLimits {
    pub max_source_bytes: usize,
    pub max_ir_items: usize,
    pub max_emitted_bytes: usize,
}
impl Default for NativeWgslLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: super::MAX_SOURCE_BYTES,
            max_ir_items: super::budget::MAX_IR_ITEMS,
            max_emitted_bytes: super::budget::MAX_EMITTED_BYTES,
        }
    }
}

/// 首域只允许显式授权的普通2D浮点纹理和非比较sampler；不开放Storage写入。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeWgslResourceKind {
    Texture2dFloat,
    Sampler,
}

/// 绑定由调用者合同提供，语言核心不猜Renderer的物理group/binding目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslResourceBinding {
    pub group: u32,
    pub binding: u32,
    pub kind: NativeWgslResourceKind,
}

/// 缺省无资源且只用基线Naga能力。授权资源不表示Renderer已绑定或可在selector中采样。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NativeWgslOptions {
    pub limits: NativeWgslLimits,
    pub resources: Vec<NativeWgslResourceBinding>,
    /// 与语言前端/Artifact共用的唯一接口，默认值参与同一程序摘要。
    pub interface: Arc<crate::MaterialParameterInterface>,
}

/// Naga对material及其被调函数的阶段反射；不是实际GPU管线创建回执。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeWgslStages {
    pub vertex: bool,
    pub fragment: bool,
    pub compute: bool,
}

/// 模块中的实际资源声明以及material调用闭包是否使用它。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslResourceReflection {
    pub name: String,
    pub binding: NativeWgslResourceBinding,
    pub used_by_material: bool,
}

/// 反射只报告结构事实。静态采样表达式数不代表动态调用/循环中的最坏采样次数。
/// Naga不证明循环终止、运行工作量上界或GPU成本；这些仍由后续公共执行合同验证。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslReflection {
    /// material可达闭包对真实输入UV1及其梯度的需求，不因ABI声明本身置位。
    pub uses_uv1: bool,
    /// material可达闭包读取真实Host时间；供原播放/重画Owner决定是否持续消费帧。
    pub uses_time_seconds: bool,
    /// 可达命名参数位图，bit为当前规范目录槽；不把dense slot作为作者身份。
    pub named_parameter_mask: u32,
    /// material可达语义纹理导入；与原十五槽共用序号，不代表已创建GPU绑定。
    pub texture_mask: u16,
    /// 至少一处使用默认/动态坐标选择的槽；明确custom=1不会借默认UV要求网格集合。
    pub default_uv_mask: u16,
    pub stages: NativeWgslStages,
    pub resources: Vec<NativeWgslResourceReflection>,
    pub function_count: usize,
    pub ir_items: usize,
    pub has_loops: bool,
    /// material可达闭包包含导数；Renderer必须使用无varying selector分支的专用管线。
    pub has_derivatives: bool,
    /// material可达调用中的静态lookup：SampleGrad/SampleLod/LoadChecked及原生采样/Load。
    /// Size/Levels不计；同一导入的多个调用分别计，不代替动态调用、循环次数或GPU成本。
    pub static_sample_expressions: usize,
}

/// WGSL writer最终使用的导出名，Renderer须按这些名称构造值和调用函数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslExports {
    pub material: String,
    pub input: String,
    pub parameters: String,
    pub surface: String,
    /// 九项有效输出按公共目录的Surface index排列；保真实writer成员名。
    pub surface_fields: [String; 9],
    pub surface_connected: String,
    /// 最终发射Struct的实际成员名，顺序为UV0/UV1/UV0dx/UV0dy/UV1dx/UV1dy。
    /// Naga可规范化尾数字标识符；宿主必须按此身份访问，不能猜测原字段拼写。
    pub input_uv_fields: [String; 6],
    /// 实际发射的parameters第8成员名，供Renderer精确读取descriptor。
    pub parameter_descriptor_field: String,
    /// CheckedLoad结果的实际发射类型及value/valid成员身份，宿主不能猜隔离前缀。
    pub texture_load_result: String,
    pub texture_load_fields: [String; 2],
}

/// 已在Naga IR中隔离符号并重新语义验证的库模块，没有引擎entry point。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslEmission {
    pub source: String,
    pub exports: NativeWgslExports,
    /// 所有类型导入桩的真实声明范围，宿主必须删除或解析，不能把类型桩送入GPU。
    pub imports: Vec<NativeWgslImportEmission>,
    /// 这些typed参数桩也必须由Host链接，不能将占位零送入GPU。
    pub parameter_imports: Vec<NativeWgslParameterImportEmission>,
}

/// 已验证参数导入的真实发射身份；稳定外名与当前布局槽分别保存。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslParameterImportEmission {
    pub parameter_name: String,
    pub slot: u32,
    pub value_type: crate::MaterialParameterType,
    pub name: String,
    pub range: std::ops::Range<usize>,
    pub used_by_material: bool,
}

/// 一条宿主语义导入的发射身份。范围来自发射WGSL重解析，不匹配作者源码文本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslImportEmission {
    pub slot: crate::MaterialGraphTextureSlot,
    pub operation: NativeWgslTextureOperation,
    pub name: String,
    pub range: std::ops::Range<usize>,
    pub used_by_material: bool,
}

/// 同一固定纹理槽的独立资源操作；查询不采样，不以slot重复拒绝Grad+Load。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NativeWgslTextureOperation {
    SampleGrad,
    SampleLod,
    LoadChecked,
    Size,
    Levels,
}

/// 原生模块保留作者源码、Naga控制流和可链接WGSL；从不降为256节点DAG。
#[derive(Debug)]
pub struct NativeWgslProgram {
    pub(super) source: Arc<str>,
    pub(super) digest: [u8; 32],
    pub(super) reflection: NativeWgslReflection,
    pub(super) mask: Option<NativeWgslMask>,
    pub(super) emission: Result<NativeWgslEmission, String>,
    pub(super) interface: Arc<crate::MaterialParameterInterface>,
    pub(super) material: naga::Handle<naga::Function>,
    pub(super) module_source_bytes: usize,
    pub(super) _module: naga::Module,
}
/// 独立硬遮罩的真实UV0调用闭包；源码已通过同一Naga验证和符号隔离。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslMask {
    pub source: String,
    pub function: String,
    pub uses_uv0: bool,
}

impl NativeWgslProgram {
    /// 缺少独立根时沿原材质覆盖路径；存在的根已完成签名和纯依赖验证。
    pub fn mask(&self) -> Option<&NativeWgslMask> {
        self.mask.as_ref()
    }
    pub(crate) fn interface_arc(&self) -> Arc<crate::MaterialParameterInterface> {
        self.interface.clone()
    }
    /// 唯一声明目录，默认值和类型已经共同编译器准入；实例值不在程序内。
    pub fn parameter_interface(&self) -> &crate::MaterialParameterInterface {
        &self.interface
    }
    /// 原作者字节，不包含自动提供的ABI；可用于Cook同源证明及错误恢复。
    pub fn author_source(&self) -> &str {
        &self.source
    }
    /// 包含ABI、编译器语义和资源授权目录的身份；不代替原文件SourceProof。
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    /// 不可变语言反射，实际设备绑定/预算仍须Renderer检查。
    pub fn reflection(&self) -> &NativeWgslReflection {
        &self.reflection
    }
    /// 受控portable资格与原IR资格分开；不能以空发射/默认零隐藏导出不足。
    pub fn emission(&self) -> Result<&NativeWgslEmission, &str> {
        self.emission.as_ref().map_err(String::as_str)
    }
    /// 原作者源码Arc，只读共享给公共Artifact；避免往返时复制正文。
    pub fn author_source_arc(&self) -> Arc<str> {
        self.source.clone()
    }
    /// 保守源/IR/发射形状收费；不是RSS或动态循环成本。
    pub fn logical_bytes(&self) -> u64 {
        super::budget::shape_bytes(
            self.source.len(),
            self.reflection.ir_items,
            self.emission
                .as_ref()
                .map_or_else(|error| error.len(), |emission| emission.source.len())
                + self
                    .mask
                    .as_ref()
                    .map_or(0, |mask| mask.source.len() + mask.function.len()),
        ) + self.interface.logical_bytes()
    }
}
impl PartialEq for NativeWgslProgram {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
            && self.digest == other.digest
            && self.reflection == other.reflection
            && self.emission == other.emission
            && self.mask == other.mask
            && self.interface == other.interface
    }
}
