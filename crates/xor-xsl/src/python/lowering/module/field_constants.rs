//! 结构字段创建期长度只懒降级原顺序中已出现的纯模块常量。
use super::*;

#[derive(Clone, Copy)]
struct Declaration<'a> {
    range_start: usize,
    value: &'a ast::Expr,
    annotation: Option<&'a ast::Expr>,
}

/// 借同一已解析作者 AST，仅缓存实际被结构字段引用的声明。
#[derive(Default)]
pub(in crate::python::lowering) struct StructureConstants<'a> {
    declarations: BTreeMap<&'a str, Declaration<'a>>,
    values: BTreeMap<usize, Value>,
}

impl<'a> StructureConstants<'a> {
    pub(super) fn index(suite: &'a [ast::Stmt]) -> Self {
        let mut index = Self::default();
        for statement in suite {
            let (target, value, annotation) = match statement {
                ast::Stmt::Assign(assignment) => {
                    let [target] = assignment.targets.as_slice() else {
                        continue;
                    };
                    (target, assignment.value.as_ref(), None)
                }
                ast::Stmt::AnnAssign(assignment) => {
                    let Some(value) = assignment.value.as_deref() else {
                        continue;
                    };
                    (
                        assignment.target.as_ref(),
                        value,
                        Some(assignment.annotation.as_ref()),
                    )
                }
                _ => continue,
            };
            if let ast::Expr::Name(name) = target {
                // 普通扫描仍负责原重复声明诊断；索引只借第一条声明。
                index
                    .declarations
                    .entry(name.id.as_str())
                    .or_insert(Declaration {
                        range_start: statement.start().to_usize(),
                        value,
                        annotation,
                    });
            }
        }
        index
    }

    pub(super) fn into_values(self) -> BTreeMap<usize, Value> {
        self.values
    }
}

impl Compiler<'_> {
    /// 普通常量扫描与前置长度上下文共用已有 typed 表达式/注解降级。
    pub(super) fn lower_module_constant(
        &mut self,
        value: &ast::Expr,
        annotation: Option<&ast::Expr>,
        ctx: &mut Context,
    ) -> Result<Value> {
        ctx.require_creation_validation = false;
        let value = self.expr(value, ctx)?;
        let mut value = if let Some(annotation) = annotation {
            let ty = self.annotation(annotation, ctx)?;
            if ty.materializes_abstract_vector(&value.ty) && value.stage == ValueStage::Const {
                self.construct(annotation, ctx, ty, vec![value])?
            } else {
                self.coerce(annotation, ctx, value, &ty)?
            }
        } else {
            value
        };
        value.require_creation_validation = ctx.require_creation_validation;
        Ok(value)
    }

    pub(in crate::python::lowering) fn read_expression_name(
        &mut self,
        name: &ast::ExprName,
        ctx: &Context,
    ) -> Result<Value> {
        let Some(before) = ctx.structure_constant_before else {
            return self.read_name(name, ctx);
        };
        let Some(declaration) = self
            .structure_constants
            .declarations
            .get(name.id.as_str())
            .copied()
        else {
            return self.read_name(name, ctx);
        };
        if declaration.range_start >= before {
            return Err(self.error(name, ctx, "结构数组长度只读取先声明的模块纯常量"));
        }
        if let Some(value) = self
            .structure_constants
            .values
            .get(&declaration.range_start)
        {
            return Ok(value.clone());
        }
        if matches!(declaration.value, ast::Expr::Call(call)
                if Self::module_declaration_kind(call).is_some()
                    || matches!(call.func.as_ref(), ast::Expr::Name(name) if name.id.as_str() == "parameter"))
        {
            return Err(self.error(name, ctx, "结构数组长度不能读取资源、override或材质参数"));
        }
        let mut definition = Context {
            constant: true,
            structure_constant_before: Some(declaration.range_start),
            ..Default::default()
        };
        let value =
            self.lower_module_constant(declaration.value, declaration.annotation, &mut definition)?;
        if value.stage != ValueStage::Const || !definition.lines.is_empty() {
            return Err(self.error(name, ctx, "结构数组长度只接受定义期纯常量"));
        }
        self.structure_constants
            .values
            .insert(declaration.range_start, value.clone());
        Ok(value)
    }
}
