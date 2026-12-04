//! 静态ptr/atomic类型注解保空间、权限和真实标量，不对不支持的后端偷换类型。
use super::super::*;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn memory_annotation(
        &self,
        e: &ast::Expr,
        ctx: &Context,
    ) -> Result<Option<Ty>> {
        self.memory_annotation_inner(e, ctx, 0)
    }
    fn memory_annotation_inner(
        &self,
        e: &ast::Expr,
        ctx: &Context,
        depth: usize,
    ) -> Result<Option<Ty>> {
        let ast::Expr::Subscript(s) = e else {
            return Ok(None);
        };
        let ast::Expr::Name(n) = s.value.as_ref() else {
            return Ok(None);
        };
        if !matches!(n.id.as_str(), "ptr" | "atomic") {
            return Ok(None);
        }
        if self.target != LoweringTarget::Module {
            return Err(self.error(e, ctx, "ptr/atomic类型只属于通用Module"));
        }
        if depth >= 64 {
            return Err(self.error(e, ctx, "内存类型注解超过64层预算"));
        }
        if n.id.as_str() == "atomic" {
            let ty = self.annotation(&s.slice, ctx)?;
            return match ty {
                Ty::Scalar(s @ (Scalar::I32 | Scalar::U32)) => Ok(Some(Ty::Atomic(s))),
                _ => Err(self.error(e, ctx, "atomic只接受i32或u32")),
            };
        }
        let ast::Expr::Tuple(t) = s.slice.as_ref() else {
            return Err(self.error(e, ctx, "ptr使用ptr[空间,类型,可选access]"));
        };
        let (space, target, access) = match t.elts.as_slice() {
            [s, t] => (s, t, None),
            [s, t, a] => (s, t, Some(a)),
            _ => return Err(self.error(e, ctx, "ptr使用ptr[空间,类型,可选access]")),
        };
        let space = Space::parse(self.declaration_string(space, ctx)?)
            .ok_or_else(|| self.error(e, ctx, "未知ptr地址空间"))?;
        let default = if matches!(space, Space::Storage | Space::Uniform) {
            Access::Read
        } else {
            Access::ReadWrite
        };
        let access = if let Some(access) = access {
            let a = match self.declaration_string(access, ctx)? {
                "read" => Access::Read,
                "read_write" => Access::ReadWrite,
                _ => return Err(self.error(e, ctx, "ptr access只接受read/read_write")),
            };
            if space != Space::Storage && a != default {
                return Err(self.error(e, ctx, "ptr权限与非Storage地址空间的默认权限冲突"));
            }
            a
        } else {
            default
        };
        let target = if let Some(ty) = self.memory_annotation_inner(target, ctx, depth + 1)? {
            ty
        } else {
            self.annotation(target, ctx)?
        };
        Ok(Some(Ty::Pointer(PointerType {
            target: Box::new(target),
            reference: Reference { space, access },
        })))
    }
}
