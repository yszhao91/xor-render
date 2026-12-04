//! 创建期抽象浮点仅转发受限词法与类型信息，数值解析及运算由 Naga 处理。
use super::*;

impl Compiler<'_> {
    pub(super) fn abstract_float_literal(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
    ) -> Result<Value> {
        if self.target != LoweringTarget::Module || !ctx.constant {
            return Err(self.error(call, ctx, "abstract_float仅用于Module创建期表达式"));
        }
        let [ast::Expr::Constant(literal)] = call.args.as_slice() else {
            return Err(self.error(call, ctx, "abstract_float需要单个Python十进制浮点字面量"));
        };
        if !call.keywords.is_empty() || !matches!(&literal.value, ast::Constant::Float(_)) {
            return Err(self.error(call, ctx, "abstract_float需要单个Python十进制浮点字面量"));
        }
        let source = if ctx.standard {
            crate::python::standard::SOURCE
        } else {
            self.source
        };
        let token = source
            .get(literal.start().to_usize()..literal.end().to_usize())
            .filter(|token| {
                !token.is_empty()
                    && token.bytes().all(|byte| {
                        matches!(byte, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-' | b'_')
                    })
            })
            .ok_or_else(|| self.error(literal, ctx, "无法读取抽象浮点字面量原始范围"))?;
        if token.len() > expression::EXPRESSION_CODE_LIMIT {
            return Err(self.error(
                literal,
                ctx,
                "单个表达式超过16KiB预算，请拆分有类型变量或函数",
            ));
        }
        let code = token.replace('_', "");
        Ok(Value::new(code, Ty::AbstractFloat).with_stage(ValueStage::Const))
    }

    /// 保留真正的 WGSL 推导向量类型，允许一标量广播或等宽逐分量构造。
    pub(super) fn abstract_float_vector(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        count: usize,
        values: &[Value],
    ) -> Result<Value> {
        if self.target != LoweringTarget::Module || !ctx.constant {
            return Err(self.error(call, ctx, "abstract_vecN仅用于Module创建期表达式"));
        }
        if !(matches!(values, [value] if value.ty == Ty::AbstractFloat)
            || values.len() == count && values.iter().all(|value| value.ty == Ty::AbstractFloat))
        {
            return Err(self.error(call, ctx, "抽象向量需要一个或等宽的抽象浮点标量"));
        }
        let components = values
            .iter()
            .map(|value| value.code.as_str())
            .collect::<Vec<_>>();
        Ok(Value::new(
            format!("vec{count}({})", components.join(",")),
            Ty::AbstractFloatVector(count),
        )
        .with_stage(ValueStage::Const))
    }

    pub(in crate::python::lowering) fn abstract_float_binary(
        &self,
        at: &impl Ranged,
        ctx: &Context,
        op: &ast::Operator,
        left: Value,
        right: Value,
    ) -> Result<Value> {
        if !left.ty.abstract_float() || left.ty != right.ty {
            return Err(self.error(at, ctx, "抽象浮点形状须相同，与具体类型混用前须显式物化"));
        }
        let operator = match op {
            ast::Operator::Add => "+",
            ast::Operator::Sub => "-",
            ast::Operator::Mult => "*",
            ast::Operator::Div => "/",
            _ => return Err(self.error(at, ctx, "抽象浮点仅支持创建期四则运算")),
        };
        Ok(Value::new(
            format!("({} {operator} {})", left.code, right.code),
            left.ty,
        )
        .with_stage(ValueStage::Const))
    }
}
