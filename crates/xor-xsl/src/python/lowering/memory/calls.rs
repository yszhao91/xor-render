//! 固定内存语义调用；原子操作保真实GPU副作用，compare结果不伪造命名结构。
use super::super::*;
fn atomic(name: &str) -> Option<(&'static str, usize)> {
    Some(match name {
        "atomic_load" => ("atomicLoad", 1),
        "atomic_store" => ("atomicStore", 2),
        "atomic_add" => ("atomicAdd", 2),
        "atomic_sub" => ("atomicSub", 2),
        "atomic_max" => ("atomicMax", 2),
        "atomic_min" => ("atomicMin", 2),
        "atomic_and" => ("atomicAnd", 2),
        "atomic_or" => ("atomicOr", 2),
        "atomic_xor" => ("atomicXor", 2),
        "atomic_exchange" => ("atomicExchange", 2),
        "atomic_compare_exchange_weak" => ("atomicCompareExchangeWeak", 3),
        _ => return None,
    })
}
impl Compiler<'_> {
    pub(in crate::python::lowering) fn memory_call(
        &mut self,
        call: &ast::ExprCall,
        ctx: &mut Context,
        name: &str,
    ) -> Result<Option<Value>> {
        let operation = atomic(name);
        if operation.is_none()
            && !matches!(
                name,
                "address_of" | "load" | "store" | "workgroup_uniform_load"
            )
        {
            return Ok(None);
        }
        if self.target != LoweringTarget::Module || ctx.constant {
            return Err(self.error(call, ctx, "内存/原子调用只属于Module运行期"));
        }
        if !call.keywords.is_empty() {
            return Err(self.error(call, ctx, "内存/原子调用使用显式位置参数"));
        }
        let count = operation.map_or(if name == "store" { 2 } else { 1 }, |(_, n)| n);
        if call.args.len() != count {
            return Err(self.error(call, ctx, "内存/原子调用参数数量不匹配"));
        }
        if name == "address_of" {
            let place = self.reference_place(&call.args[0], ctx)?;
            return Ok(Some(Value::new(
                format!("(&{})", place.value.code),
                Ty::Pointer(PointerType {
                    target: Box::new(place.value.ty),
                    reference: place.reference,
                }),
            )));
        }
        let pointer = self.expr(&call.args[0], ctx)?;
        let Ty::Pointer(ty) = &pointer.ty else {
            return Err(self.error(&call.args[0], ctx, "内存/原子调用需要真实pointer"));
        };
        if let Some((wgsl, _)) = operation {
            let Ty::Atomic(scalar) = ty.target.as_ref() else {
                return Err(self.error(call, ctx, "atomic调用需要指向atomic[i32/u32]的pointer"));
            };
            if !matches!(ty.reference.space, Space::Storage | Space::Workgroup)
                || ty.reference.access != Access::ReadWrite
            {
                return Err(self.error(call, ctx, "atomic操作需要可读写Storage/Workgroup原子地址"));
            }
            let scalar = *scalar;
            let mut values = vec![pointer.code];
            for argument in call.args.iter().skip(1) {
                let v = self.expr(argument, ctx)?;
                values.push(self.coerce(argument, ctx, v, &Ty::Scalar(scalar))?.code);
            }
            let result = if name == "atomic_store" {
                Ty::Void
            } else if name == "atomic_compare_exchange_weak" {
                Ty::BuiltinResult(BuiltinResult::AtomicCompare(scalar))
            } else {
                Ty::Scalar(scalar)
            };
            return self
                .emit_memory_result(call, ctx, format!("{wgsl}({})", values.join(",")), result)
                .map(Some);
        }
        if name == "workgroup_uniform_load" {
            if ty.reference.space != Space::Workgroup {
                return Err(self.error(call, ctx, "workgroup_uniform_load需要Workgroup地址空间"));
            }
            let result = match ty.target.as_ref() {
                Ty::Atomic(scalar) => Ty::Scalar(*scalar),
                value if self.copyable_type(value) => value.clone(),
                _ => {
                    return Err(self.error(
                        call,
                        ctx,
                        "workgroup_uniform_load需要可构造值或单个原子",
                    ));
                }
            };
            // 只投影原生同步语句，指针和值的一致性由共同 Core 检查。
            return self
                .emit_memory_result(
                    call,
                    ctx,
                    format!("workgroupUniformLoad({})", pointer.code),
                    result,
                )
                .map(Some);
        }
        if matches!(ty.target.as_ref(), Ty::Atomic(_)) {
            return Err(self.error(
                call,
                ctx,
                "atomic内存必须使用标准原子操作，不能普通load/store",
            ));
        }
        if name == "load" {
            let result = *ty.target.clone();
            let code = format!("(*{})", pointer.code);
            if !self.copyable_type(&result) {
                return Ok(Some(Value::new(code, result)));
            }
            return self.emit_memory_result(call, ctx, code, result).map(Some);
        }
        if ty.reference.access != Access::ReadWrite {
            return Err(self.error(call, ctx, "readonly pointer不能store写回"));
        }
        if !self.copyable_type(&ty.target) {
            return Err(self.error(call, ctx, "store不能按值写入含atomic/unsized/pointer的类型"));
        }
        let target = *ty.target.clone();
        let value = self.expr(&call.args[1], ctx)?;
        let value = self.coerce(call, ctx, value, &target)?;
        self.emit(ctx, call, format!("*{} = {};", pointer.code, value.code));
        Ok(Some(Value::new("", Ty::Void)))
    }
    fn emit_memory_result(
        &mut self,
        at: &impl Ranged,
        ctx: &mut Context,
        code: String,
        ty: Ty,
    ) -> Result<Value> {
        if ty == Ty::Void {
            self.emit(ctx, at, format!("{code};"));
            return Ok(Value::new("", ty));
        }
        let name = self.fresh();
        self.emit(ctx, at, format!("let {name} = {code};"));
        Ok(Value::new(name, ty))
    }
}
