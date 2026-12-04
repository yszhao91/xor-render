//! 表面构造只连接公共目录的effective端口；零构造不等于启用任何光学状态。
use super::*;
impl Compiler<'_> {
    pub(super) fn surface(&mut self, call: &ast::ExprCall, ctx: &mut Context) -> Result<Value> {
        if !call.args.is_empty() {
            return Err(self.error(call, ctx, "surface使用命名输出"));
        }
        let mut fields = crate::MaterialSurfaceField::ALL
            .into_iter()
            .map(|field| {
                let value_type = field.descriptor().surface.unwrap().location.value_type;
                format!("{}()", value_type.wgsl_type_name())
            })
            .collect::<Vec<_>>();
        let mut connected = 0u32;
        for keyword in &call.keywords {
            let descriptor = keyword
                .arg
                .as_ref()
                .and_then(|name| crate::material_field(name.as_str()))
                .filter(|field| field.surface.is_some())
                .ok_or_else(|| self.error(&keyword.value, ctx, "未知surface输出或**展开"))?;
            let output = descriptor.surface.unwrap();
            if connected & output.connected_bit() != 0 {
                return Err(self.error(&keyword.value, ctx, "surface输出重复"));
            }
            let ty = Self::field_type(output.location.value_type);
            let value = self.expr(&keyword.value, ctx)?;
            if value.ty.width() != ty.width() {
                return Err(self.error(&keyword.value, ctx, "surface输出类型不匹配"));
            }
            fields[output.location.index] = self.coerce(&keyword.value, ctx, value, &ty)?.code;
            connected |= output.connected_bit();
        }
        Ok(Value::new(
            format!("XorSurface({},{connected}u)", fields.join(",")),
            Ty::Surface,
        ))
    }
}
