//! 前端类型保持真实整数/布尔及复合布局；最终合法性由共同Naga再验。
use super::predeclared::BuiltinResult;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Scalar {
    Bool,
    I32,
    U32,
    F32,
    F16,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Ty {
    Void,
    /// 仅保留创建期浮点形状；具体 GPU 类型仍沿 Scalar 处理。
    AbstractFloat,
    AbstractFloatVector(usize),
    Scalar(Scalar),
    Vector(Scalar, usize),
    Matrix(usize, usize),
    Array(Box<Ty>, usize),
    /// 仅工作组最外层的数组，真实长度在所选管线创建时由 Core 求值。
    WorkgroupArray(Box<Ty>, String),
    RuntimeArray(Box<Ty>),
    Struct(String),
    Surface,
    Input,
    Parameters,
    TextureLoad,
    Symbol(String),
    Resource(super::resources::ResourceTy),
    Pointer(super::memory::PointerType),
    Atomic(Scalar),
    BuiltinResult(BuiltinResult),
}
impl Ty {
    pub(super) fn wgsl(&self) -> String {
        match self {
            Self::Void => String::new(),
            Self::Scalar(s) => s.wgsl().into(),
            Self::Vector(s, n) => format!("vec{n}<{}>", s.wgsl()),
            Self::Matrix(c, r) => format!("mat{c}x{r}<f32>"),
            Self::Array(t, n) => format!("array<{}, {n}>", t.wgsl()),
            Self::WorkgroupArray(t, n) => format!("array<{}, {n}>", t.wgsl()),
            Self::RuntimeArray(t) => format!("array<{}>", t.wgsl()),
            Self::Struct(name) => name.clone(),
            Self::Surface => "XorSurface".into(),
            Self::Input => "XorSurfaceInput".into(),
            Self::Parameters => "XorMaterialParameters".into(),
            Self::TextureLoad => "XorTextureLoad".into(),
            Self::Symbol(_) => String::new(),
            Self::Resource(resource) => resource.wgsl(),
            Self::Pointer(pointer) => pointer.wgsl(),
            Self::Atomic(s) => format!("atomic<{}>", s.wgsl()),
            Self::AbstractFloat | Self::AbstractFloatVector(_) | Self::BuiltinResult(_) => {
                String::new()
            }
        }
    }
    pub(super) fn abstract_float(&self) -> bool {
        matches!(self, Self::AbstractFloat | Self::AbstractFloatVector(_))
    }
    pub(super) fn materializes_abstract_vector(&self, from: &Self) -> bool {
        matches!((self, from),
            (Self::Vector(Scalar::F32 | Scalar::F16, to), Self::AbstractFloatVector(w)) if to == w)
    }
    pub(super) fn numeric(&self) -> bool {
        matches!(self,Self::Scalar(s)|Self::Vector(s,_) if *s!=Scalar::Bool)
            || matches!(self, Self::Matrix(..))
    }
    pub(super) fn scalar(&self) -> Option<Scalar> {
        match self {
            Self::Scalar(s) | Self::Vector(s, _) => Some(*s),
            _ => None,
        }
    }
    pub(super) fn width(&self) -> usize {
        match self {
            Self::Vector(_, n) | Self::AbstractFloatVector(n) => *n,
            _ => 1,
        }
    }
    pub(super) fn with_scalar(&self, s: Scalar) -> Self {
        match self {
            Self::Vector(_, n) => Self::Vector(s, *n),
            _ => Self::Scalar(s),
        }
    }
    pub(super) fn integer(&self) -> bool {
        matches!(self, Self::Scalar(Scalar::I32 | Scalar::U32))
    }
}
impl Scalar {
    pub(super) fn wgsl(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::I32 => "i32",
            Self::U32 => "u32",
            Self::F32 => "f32",
            Self::F16 => "f16",
        }
    }
}
/// 生成 WGSL 的表达式阶段；数值已知不代表 const，运行时变量不得被反推提升。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ValueStage {
    Const,
    Override,
    #[default]
    Runtime,
}
#[derive(Clone, Debug)]
pub(super) struct Value {
    pub code: String,
    pub ty: Ty,
    pub integer: Option<i64>,
    /// 模块纯常量的抽象浮点来源需要保留到 WGSL 创建期验证。
    pub require_creation_validation: bool,
    pub stage: ValueStage,
}
impl Value {
    pub(super) fn with_stage(mut self, stage: ValueStage) -> Self {
        self.stage = stage;
        self
    }
    pub(super) fn joined_stage(values: &[Self]) -> ValueStage {
        values
            .iter()
            .map(|value| value.stage)
            .max()
            .unwrap_or(ValueStage::Const)
    }
    pub(super) fn new(code: impl Into<String>, ty: Ty) -> Self {
        Self {
            code: code.into(),
            ty,
            integer: None,
            require_creation_validation: false,
            stage: ValueStage::Runtime,
        }
    }
}
pub(super) fn join(a: &Ty, b: &Ty) -> Option<Ty> {
    if a.abstract_float() || b.abstract_float() {
        return None;
    }
    if a == b {
        return Some(a.clone());
    }
    if !a.numeric() || !b.numeric() {
        return None;
    }
    let (Some(sa), Some(sb)) = (a.scalar(), b.scalar()) else {
        return None;
    };
    if (sa == Scalar::F16 || sb == Scalar::F16) && sa != sb {
        return None;
    }
    if sa != sb && sa != Scalar::F32 && sb != Scalar::F32 {
        return None;
    }
    let s = if sa == Scalar::F32 || sb == Scalar::F32 {
        Scalar::F32
    } else {
        sa
    };
    match (a.width(), b.width()) {
        (1, 1) => Some(Ty::Scalar(s)),
        (1, n) | (n, 1) => Some(Ty::Vector(s, n)),
        (m, n) if m == n => Some(Ty::Vector(s, n)),
        _ => None,
    }
}
