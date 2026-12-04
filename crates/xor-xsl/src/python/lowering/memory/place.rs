//! 全部取址和原赋值共用一个字段/索引遍历，读引用资格不被写权限阻挡。
use super::super::*;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn require_writable(
        &self,
        e: &impl Ranged,
        ctx: &Context,
        p: &Place,
    ) -> Result<()> {
        if p.reference.access == Access::Read {
            return Err(self.error(e, ctx, "此地址空间/访问权限只读，不能写入"));
        }
        Ok(())
    }
    pub(in crate::python::lowering) fn reference_place(
        &mut self,
        e: &ast::Expr,
        ctx: &mut Context,
    ) -> Result<Place> {
        let result = match e {
            ast::Expr::Name(n) => {
                if !ctx.scope.contains_key(n.id.as_str())
                    && ctx.escaped_anonymous.contains(n.id.as_str())
                {
                    return Err(self.error(
                        e,
                        ctx,
                        "匿名结果已离开声明作用域，不能跨分支/循环取址或写入",
                    ));
                }
                if let Some(value) = ctx
                    .scope
                    .get(n.id.as_str())
                    .filter(|_| ctx.locals.contains_key(n.id.as_str()))
                {
                    Place {
                        value: value.clone(),
                        reference: Reference {
                            space: Space::Function,
                            access: Access::ReadWrite,
                        },
                    }
                } else if !ctx.local_names.contains(n.id.as_str()) {
                    let global = self.globals.get(n.id.as_str()).ok_or_else(|| {
                        self.error(e, ctx, "可寻址对象必须是已初始化局部或模块地址空间")
                    })?;
                    let reference = global
                        .reference
                        .ok_or_else(|| self.error(e, ctx, "此模块符号不是可寻址的内存变量"))?;
                    Place {
                        value: global.value.clone(),
                        reference,
                    }
                } else {
                    return Err(self.error(e, ctx, "可寻址对象必须已初始化，不能取临时值地址"));
                }
            }
            ast::Expr::Attribute(a) => {
                let base = self.reference_place(&a.value, ctx)?;
                if matches!(base.value.ty, Ty::Vector(..)) && a.attr.as_str().len() != 1 {
                    return Err(self.error(e, ctx, "多通道Swizzle不能取址或写入"));
                }
                Place {
                    value: self.attribute(e, ctx, base.value, a.attr.as_str())?,
                    reference: base.reference,
                }
            }
            ast::Expr::Subscript(s) => {
                let base = self.reference_place(&s.value, ctx)?;
                let index = self.expr(&s.slice, ctx)?;
                if !index.ty.integer() {
                    return Err(self.error(e, ctx, "内存下标必须为整数"));
                }
                let (ty, count) = match &base.value.ty {
                    Ty::Array(t, n) => (*t.clone(), Some(*n)),
                    Ty::RuntimeArray(t) | Ty::WorkgroupArray(t, _) => (*t.clone(), None),
                    Ty::Vector(s, n) => (Ty::Scalar(*s), Some(*n)),
                    Ty::Matrix(c, r) => (Ty::Vector(Scalar::F32, *r), Some(*c)),
                    _ => return Err(self.error(e, ctx, "此内存类型不能下标访问")),
                };
                if index
                    .integer
                    .is_some_and(|i| i < 0 || count.is_some_and(|n| i as usize >= n))
                {
                    return Err(self.error(e, ctx, "静态写入下标越界"));
                }
                let name = self.fresh();
                self.emit(ctx, e, format!("let {name} = {};", index.code));
                Place {
                    value: Value::new(format!("{}[{name}]", base.value.code), ty),
                    reference: base.reference,
                }
            }
            ast::Expr::Call(call)
                if !self.functions.contains_key("load")
                    && matches!(call.func.as_ref(),ast::Expr::Name(n)if n.id.as_str()=="load") =>
            {
                let [arg] = call.args.as_slice() else {
                    return Err(self.error(e, ctx, "load接受一个pointer"));
                };
                if !call.keywords.is_empty() {
                    return Err(self.error(e, ctx, "load不接受命名实参"));
                }
                let pointer = self.expr(arg, ctx)?;
                let Ty::Pointer(ty) = pointer.ty else {
                    return Err(self.error(e, ctx, "load需要真实pointer"));
                };
                Place {
                    value: Value::new(format!("(*{})", pointer.code), *ty.target),
                    reference: ty.reference,
                }
            }
            _ => {
                return Err(self.error(
                    e,
                    ctx,
                    "取址目标必须是真实字段/索引/内存变量，不能是临时值",
                ));
            }
        };
        Ok(result)
    }
}
