//! 原参数与15纹理槽目录只引用唯一Owner；采样交给引擎语义导入链接。
use super::*;
impl Compiler<'_> {
    pub(super) fn context_intrinsic(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: Vec<Value>,
    ) -> Result<Value> {
        if self.mask_context && name == "uv" {
            if values.is_empty() || matches!(values.as_slice(), [value] if value.integer == Some(0))
            {
                return Ok(Value::new("mask_uv", Ty::Vector(Scalar::F32, 2)));
            }
            return Err(self.error(call, ctx, "作者遮罩首域只提供真实UV0"));
        }
        match (name, values.as_slice()) {
            ("time_seconds", []) => Ok(Value::new("input.time_seconds", Ty::Scalar(Scalar::F32))),
            ("camera_position" | "camera_forward", []) => Ok(Value::new(
                format!("input.{name}"),
                Ty::Vector(Scalar::F32, 3),
            )),
            ("is_orthographic", []) => {
                Ok(Value::new("input.orthographic", Ty::Scalar(Scalar::Bool)))
            }
            ("fragment_position" | "viewport_origin" | "viewport_size", []) => Ok(Value::new(
                format!("input.{name}"),
                Ty::Vector(Scalar::F32, 2),
            )),
            ("uv", []) => Ok(Value::new("input.uv0", Ty::Vector(Scalar::F32, 2))),
            ("uv", [v]) if v.integer == Some(0) || v.integer == Some(1) => Ok(Value::new(
                format!("input.uv{}", v.integer.unwrap()),
                Ty::Vector(Scalar::F32, 2),
            )),
            ("world_position", []) => Ok(Value::new(
                "input.world_position",
                Ty::Vector(Scalar::F32, 3),
            )),
            ("normal_world", []) => {
                Ok(Value::new("input.normal_world", Ty::Vector(Scalar::F32, 3)))
            }
            ("tangent_world", []) => Ok(Value::new(
                "input.tangent_world",
                Ty::Vector(Scalar::F32, 4),
            )),
            ("param", [v]) => {
                let Ty::Symbol(key) = &v.ty else {
                    return Err(self.error(call, ctx, "参数名称必须是编译期字符串"));
                };
                let field = crate::material_field(key)
                    .and_then(|field| field.parameter)
                    .ok_or_else(|| self.error(call, ctx, "未知材质参数"))?;
                let ty = Self::field_type(field.value_type);
                Ok(Value::new(format!("parameters.{key}"), ty))
            }
            _ => Err(self.error(call, ctx, "内建上下文函数参数不匹配")),
        }
    }
}
