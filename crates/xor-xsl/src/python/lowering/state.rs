//! 有界编译状态；函数体/来源表在唯一前端内装配，不引入第二运行时。
use super::*;
pub(super) type Result<T> = std::result::Result<T, XslDiagnostic>;
pub(super) type Scope = BTreeMap<String, Value>;
#[derive(Clone)]
pub(super) struct Definition {
    pub ast: ast::StmtFunctionDef,
    pub standard: bool,
}
#[derive(Clone)]
pub(super) struct Structure {
    pub name: String,
    pub fields: Vec<(String, Ty)>,
    pub offset: usize,
    pub field_attributes: Vec<IOAttributes>,
    pub field_offsets: Vec<usize>,
    pub runtime_array: bool,
    pub copyable: bool,
}
#[derive(Clone)]
pub(super) struct Line {
    pub text: String,
    pub offset: usize,
    pub standard: bool,
}
#[derive(Default)]
pub(super) struct Context {
    pub scope: Scope,
    pub locals: BTreeMap<String, Value>,
    pub local_names: BTreeSet<String>,
    pub global_names: BTreeSet<String>,
    pub escaped_anonymous: BTreeSet<String>,
    pub lines: Vec<Line>,
    pub standard: bool,
    /// 定义期默认值只允许常量构造与数学，不读取GPU上下文。
    pub constant: bool,
    /// 当前模块值表达式是否读到了需保留的抽象浮点来源。
    pub require_creation_validation: bool,
    /// 需要管线创建期求值的属性可以读取模块 override。
    pub creation_overrides: bool,
    /// 字段长度上下文仅能读取此作者字节位置之前的纯常量。
    pub structure_constant_before: Option<usize>,
    pub loops: usize,
    pub break_flags: Vec<Option<String>>,
    pub returns: Vec<(usize, Value)>,
    pub return_type: Option<Ty>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flow {
    Continue,
    Return,
    Break,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LoweringTarget {
    Surface,
    Module,
}
#[derive(Clone)]
pub(super) struct Global {
    pub value: Value,
    pub reference: Option<Reference>,
    pub override_value: bool,
}
#[derive(Clone)]
pub(super) struct Entry {
    pub stage: EntryStage,
    pub workgroup_size: [String; 3],
    pub arguments: Vec<IoType>,
    pub result: Option<IoType>,
}
pub(super) struct Compiler<'a> {
    pub target: LoweringTarget,
    /// 独立遮罩根和其辅助函数只携真实UV0，不构造表面伪上下文。
    pub mask_context: bool,
    pub globals: BTreeMap<String, Global>,
    pub global_lines: Vec<Line>,
    pub directive_lines: Vec<Line>,
    pub entries: BTreeMap<String, Entry>,
    pub array_lengths: BTreeMap<String, u32>,
    pub array_length_source_bytes: usize,
    pub source: &'a str,
    pub filename: &'a str,
    pub functions: BTreeMap<String, Definition>,
    pub structures: BTreeMap<String, Structure>,
    pub constants: Scope,
    pub structure_constants: super::module::StructureConstants<'a>,
    pub parameters: BTreeMap<String, crate::MaterialParameterDeclaration>,
    pub instances: BTreeMap<(String, Vec<Ty>, bool), (String, Ty)>,
    pub stack: Vec<String>,
    pub output: Vec<Line>,
    pub next: usize,
    pub steps: usize,
    pub depth: usize,
}
impl<'a> Compiler<'a> {
    pub(super) fn new(source: &'a str, filename: &'a str) -> Self {
        Self {
            target: LoweringTarget::Surface,
            mask_context: false,
            globals: BTreeMap::new(),
            global_lines: Vec::new(),
            directive_lines: Vec::new(),
            entries: BTreeMap::new(),
            array_lengths: BTreeMap::new(),
            array_length_source_bytes: 0,
            source,
            filename,
            functions: BTreeMap::new(),
            structures: BTreeMap::new(),
            constants: Scope::new(),
            structure_constants: Default::default(),
            parameters: BTreeMap::new(),
            instances: BTreeMap::new(),
            stack: Vec::new(),
            output: Vec::new(),
            next: 0,
            steps: 0,
            depth: 0,
        }
    }
    pub(super) fn error(
        &self,
        at: &impl Ranged,
        ctx: &Context,
        msg: impl Into<String>,
    ) -> XslDiagnostic {
        let (source, file) = if ctx.standard {
            (super::super::standard::SOURCE, "<xsl.standard>")
        } else {
            (self.source, self.filename)
        };
        XslDiagnostic::at(source, file, at.start().to_usize(), msg)
    }
    pub(super) fn tick(&mut self, at: &impl Ranged, ctx: &Context) -> Result<()> {
        self.steps += 1;
        if self.steps > 65536 {
            return Err(self.error(at, ctx, "有类型编译工作超过65536步"));
        }
        Ok(())
    }
    pub(super) fn fresh(&mut self) -> String {
        loop {
            let name = format!("xv{}", self.next);
            self.next += 1;
            if !self.globals.contains_key(&name)
                && !self.functions.contains_key(&name)
                && !self.constants.contains_key(&name)
                && !self.structures.contains_key(&name)
            {
                return name;
            }
        }
    }
    pub(super) fn emit(&self, ctx: &mut Context, at: &impl Ranged, text: impl Into<String>) {
        ctx.lines.push(Line {
            text: text.into(),
            offset: at.start().to_usize(),
            standard: ctx.standard,
        });
    }
    pub(super) fn coerce(
        &self,
        at: &impl Ranged,
        ctx: &Context,
        v: Value,
        to: &Ty,
    ) -> Result<Value> {
        if matches!(v.ty, Ty::AbstractFloatVector(_)) {
            return Err(self.error(at, ctx, "抽象向量须在Module创建期具体化为同宽的f32/f16向量"));
        }
        if v.ty == Ty::AbstractFloat {
            return Err(self.error(at, ctx, "抽象浮点须用 f32(值) 或 f16(值) 显式物化"));
        }
        if &v.ty == to {
            return Ok(v);
        }
        let numeric = v.ty.numeric() && to.numeric();
        let (from_scalar, to_scalar) = (v.ty.scalar(), to.scalar());
        let compatible = numeric
            && from_scalar.is_some()
            && to_scalar.is_some()
            && (v.ty.width() == to.width() || v.ty.width() == 1)
            && (from_scalar == to_scalar
                || to_scalar == Some(Scalar::F32) && from_scalar != Some(Scalar::F16));
        if compatible {
            return Ok(
                Value::new(format!("{}({})", to.wgsl(), v.code), to.clone()).with_stage(v.stage)
            );
        }
        Err(self.error(
            at,
            ctx,
            format!("类型不匹配：{:?}不能隐式转换到{to:?}", v.ty),
        ))
    }
    pub(super) fn boolean(&self, at: &impl Ranged, ctx: &Context, v: &Value) -> Result<()> {
        if v.ty == Ty::Scalar(Scalar::Bool) {
            Ok(())
        } else {
            Err(self.error(at, ctx, "控制条件必须是bool，不能隐式转换数值"))
        }
    }
}
