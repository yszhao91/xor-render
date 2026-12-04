//! 模块声明只形成同一typed接口和只读引用，不执行Host或持有实例覆盖。
use super::*;
use crate::{
    MaterialParameterDeclaration as Declaration, MaterialParameterInterface as Interface,
    MaterialParameterType as Type,
};

impl Compiler<'_> {
    pub(super) fn read_name(&self, name: &ast::ExprName, ctx: &Context) -> Result<Value> {
        if let Some(value) = ctx.scope.get(name.id.as_str()) {
            return Ok(value.clone());
        }
        if ctx.escaped_anonymous.contains(name.id.as_str()) {
            return Err(self.error(
                name,
                ctx,
                "匿名结果仅在内层分支/循环声明，跨作用域合流暂未支持；请先在外层以真实结果初始化",
            ));
        }
        if !ctx.local_names.contains(name.id.as_str()) {
            if let Some(global) = self.globals.get(name.id.as_str()) {
                if ctx.constant && !(ctx.creation_overrides && global.override_value) {
                    return Err(self.error(
                        name,
                        ctx,
                        if global.override_value {
                            "override引用不是定义期常量默认值"
                        } else {
                            "定义期常量不能读取GPU地址空间"
                        },
                    ));
                }
                return Ok(global.value.clone());
            }
            if let Some(declaration) = self.parameters.get(name.id.as_str()) {
                if self.mask_context {
                    return Err(self.error(name, ctx, "作者遮罩首域不读取命名参数"));
                }
                if ctx.constant {
                    return Err(self.error(name, ctx, "参数引用不能用于定义期常量或默认值"));
                }
                return Ok(Value::new(
                    format!("{}(parameters)", declaration.native_symbol()),
                    Self::field_type(declaration.value_type()),
                ));
            }
            if let Some(value) = self.constants.get(name.id.as_str()) {
                return Ok(value.clone());
            }
        }
        Err(self.error(
            name,
            ctx,
            format!("变量未定义或并非所有路径赋值：{}", name.id),
        ))
    }
    pub(super) fn field_type(ty: Type) -> Ty {
        match ty {
            Type::Bool => Ty::Scalar(Scalar::Bool),
            Type::I32 => Ty::Scalar(Scalar::I32),
            Type::U32 => Ty::Scalar(Scalar::U32),
            Type::F32 => Ty::Scalar(Scalar::F32),
            Type::Vec2 => Ty::Vector(Scalar::F32, 2),
            Type::Vec3 => Ty::Vector(Scalar::F32, 3),
            Type::Vec4 => Ty::Vector(Scalar::F32, 4),
        }
    }
    pub(super) fn parameter_declaration(
        &mut self,
        target: &ast::Expr,
        expression: &ast::Expr,
        outer: Option<&ast::Expr>,
        ctx: &Context,
    ) -> Result<bool> {
        let ast::Expr::Call(call) = expression else {
            return Ok(false);
        };
        if !matches!(&*call.func, ast::Expr::Name(name) if name.id.as_str()=="parameter") {
            return Ok(false);
        }
        let ast::Expr::Name(variable) = target else {
            return Err(self.error(target, ctx, "参数声明须赋给单个模块变量"));
        };
        if self.parameters.contains_key(variable.id.as_str())
            || self.constants.contains_key(variable.id.as_str())
        {
            return Err(self.error(target, ctx, "模块变量名称重复"));
        }
        let [name, annotation] = call.args.as_slice() else {
            return Err(self.error(call, ctx, "parameter使用外名、类型和default命名实参"));
        };
        let ast::Expr::Constant(name) = name else {
            return Err(self.error(name, ctx, "参数外名必须是字符串字面量"));
        };
        let ast::Constant::Str(external) = &name.value else {
            return Err(self.error(name, ctx, "参数外名必须是字符串字面量"));
        };
        let [default] = call.keywords.as_slice() else {
            return Err(self.error(call, ctx, "parameter必须且仅提供default命名实参"));
        };
        if default
            .arg
            .as_ref()
            .is_none_or(|name| name.as_str() != "default")
        {
            return Err(self.error(call, ctx, "parameter必须且仅提供default命名实参"));
        }
        let value = self.parameter_default(&default.value, ctx)?;
        let expected = self.annotation(annotation, ctx)?;
        let actual = Self::field_type(value.value_type());
        if let Some(outer) = outer
            && self.annotation(outer, ctx)? != actual
        {
            return Err(self.error(outer, ctx, "参数外层注解与typed default不同型"));
        }
        if expected != actual {
            return Err(self.error(annotation, ctx, "参数显式类型必须与typed default同型"));
        }
        let declaration = Declaration::new(external.clone(), value)
            .map_err(|error| self.error(name, ctx, error.to_string()))?;
        let mut declarations = self.parameters.values().cloned().collect::<Vec<_>>();
        declarations.push(declaration.clone());
        Interface::new(declarations).map_err(|error| self.error(call, ctx, error.to_string()))?;
        self.parameters.insert(variable.id.to_string(), declaration);
        Ok(true)
    }
}
