//! 默认值只读AST字面量/typed构造，数值准入仍调用唯一MaterialParameterValue Owner。
use super::*;
use crate::MaterialParameterValue as Parameter;

impl Compiler<'_> {
    pub(super) fn parameter_default(
        &self,
        expression: &ast::Expr,
        ctx: &Context,
    ) -> Result<Parameter> {
        self.parameter_default_at(expression, ctx, 0)
    }
    fn parameter_default_at(
        &self,
        expression: &ast::Expr,
        ctx: &Context,
        depth: usize,
    ) -> Result<Parameter> {
        if depth >= 64 {
            return Err(self.error(expression, ctx, "参数默认值超过64层AST预算"));
        }
        let value = match expression {
            ast::Expr::Constant(constant) => match &constant.value {
                ast::Constant::Bool(value) => Parameter::Bool(*value),
                ast::Constant::Float(value) => Parameter::F32(*value as f32),
                ast::Constant::Int(value) => {
                    let value = value
                        .to_string()
                        .parse::<i64>()
                        .map_err(|_| self.error(expression, ctx, "默认整数超出32位域"))?;
                    if let Ok(value) = i32::try_from(value) {
                        Parameter::I32(value)
                    } else {
                        Parameter::U32(
                            u32::try_from(value)
                                .map_err(|_| self.error(expression, ctx, "默认整数超出32位域"))?,
                        )
                    }
                }
                _ => return Err(self.error(expression, ctx, "默认值只接受typed字面量和构造")),
            },
            ast::Expr::UnaryOp(unary) => {
                let value = self.parameter_default_at(&unary.operand, ctx, depth + 1)?;
                match (unary.op, value) {
                    (
                        ast::UnaryOp::UAdd,
                        value @ (Parameter::F32(_) | Parameter::I32(_) | Parameter::U32(_)),
                    ) => value,
                    (ast::UnaryOp::USub, Parameter::F32(value)) => Parameter::F32(-value),
                    (ast::UnaryOp::USub, Parameter::I32(value)) => Parameter::I32(
                        value
                            .checked_neg()
                            .ok_or_else(|| self.error(expression, ctx, "默认整数取负溢出"))?,
                    ),
                    (ast::UnaryOp::USub, Parameter::U32(2147483648)) => Parameter::I32(i32::MIN),
                    _ => {
                        return Err(self.error(
                            expression,
                            ctx,
                            "默认值一元运算只支持有限数字的正负号",
                        ));
                    }
                }
            }
            ast::Expr::Call(call) => self.parameter_constructor(call, ctx, depth + 1)?,
            _ => {
                return Err(self.error(
                    expression,
                    ctx,
                    "默认值只接受typed字面量和构造，不读取Host、变量或调用函数",
                ));
            }
        };
        value
            .validate()
            .map_err(|error| self.error(expression, ctx, error.to_string()))?;
        Ok(value)
    }
    fn parameter_constructor(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        depth: usize,
    ) -> Result<Parameter> {
        let ast::Expr::Name(name) = call.func.as_ref() else {
            return Err(self.error(call, ctx, "默认值只接受命名typed构造"));
        };
        if !call.keywords.is_empty() || call.args.len() > 4 {
            return Err(self.error(call, ctx, "默认构造不接受命名实参或超过4个构造分量"));
        }
        let values = call
            .args
            .iter()
            .map(|value| self.parameter_default_at(value, ctx, depth))
            .collect::<Result<Vec<_>>>()?;
        let wrong = || self.error(call, ctx, "默认构造的类型或分量数不匹配");
        let value = match (name.id.as_str(), values.as_slice()) {
            ("bool", [Parameter::Bool(value)]) => Parameter::Bool(*value),
            ("int" | "i32", [Parameter::I32(value)]) => Parameter::I32(*value),
            ("int" | "i32", [Parameter::U32(value)]) => {
                Parameter::I32(i32::try_from(*value).map_err(|_| wrong())?)
            }
            ("u32", [Parameter::U32(value)]) => Parameter::U32(*value),
            ("u32", [Parameter::I32(value)]) => {
                Parameter::U32(u32::try_from(*value).map_err(|_| wrong())?)
            }
            ("float" | "f32", [value]) => Parameter::F32(match value {
                Parameter::F32(v) => *v,
                Parameter::I32(v) => *v as f32,
                Parameter::U32(v) => *v as f32,
                _ => return Err(wrong()),
            }),
            ("vec2" | "vec3" | "vec4", _) => {
                let width = match name.id.as_str() {
                    "vec2" => 2,
                    "vec3" => 3,
                    _ => 4,
                };
                let mut components = Vec::new();
                for value in values {
                    match value {
                        Parameter::F32(value) => components.push(value),
                        Parameter::I32(value) => components.push(value as f32),
                        Parameter::U32(value) => components.push(value as f32),
                        Parameter::Vec2(value) => components.extend(value),
                        Parameter::Vec3(value) => components.extend(value),
                        Parameter::Vec4(value) => components.extend(value),
                        _ => return Err(wrong()),
                    }
                    if components.len() > 4 {
                        return Err(wrong());
                    }
                }
                if components.len() == 1 {
                    components.resize(width, components[0]);
                }
                match (width, components.as_slice()) {
                    (2, [x, y]) => Parameter::Vec2([*x, *y]),
                    (3, [x, y, z]) => Parameter::Vec3([*x, *y, *z]),
                    (4, [x, y, z, w]) => Parameter::Vec4([*x, *y, *z, *w]),
                    _ => return Err(wrong()),
                }
            }
            _ => return Err(self.error(call, ctx, "默认值只接受bool/i32/u32/f32/vec2/3/4构造")),
        };
        Ok(value)
    }
}
