//! IO/布局属性仅从有限AST构造读取；实际阶段/类型合法性由共同Naga核检查。
use super::super::*;
use super::types::IOBinding;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn io_annotation(
        &mut self,
        e: &ast::Expr,
        ctx: &Context,
    ) -> Result<IoType> {
        self.io_annotation_inner(e, ctx, 0)
    }
    fn io_annotation_inner(
        &mut self,
        e: &ast::Expr,
        ctx: &Context,
        depth: usize,
    ) -> Result<IoType> {
        if depth >= 64 {
            return Err(self.error(e, ctx, "IO类型注解超过64层预算"));
        }
        let ast::Expr::Subscript(s) = e else {
            return Ok(IoType {
                ty: self.value_annotation(e, ctx)?,
                attributes: IOAttributes::default(),
            });
        };
        let ast::Expr::Name(name) = s.value.as_ref() else {
            return Ok(IoType {
                ty: self.value_annotation(e, ctx)?,
                attributes: IOAttributes::default(),
            });
        };
        if !matches!(name.id.as_str(), "builtin" | "location" | "Annotated") {
            return Ok(IoType {
                ty: self.value_annotation(e, ctx)?,
                attributes: IOAttributes::default(),
            });
        }
        if self.target != LoweringTarget::Module {
            return Err(self.error(e, ctx, "阶段IO属性只属于Module"));
        }
        let ast::Expr::Tuple(t) = s.slice.as_ref() else {
            return Err(self.error(e, ctx, "IO注解包含值类型与静态属性"));
        };
        let Some((ty, metadata)) = t.elts.split_first() else {
            return Err(self.error(e, ctx, "IO注解缺少真实值类型"));
        };
        let mut result = self.io_annotation_inner(ty, ctx, depth + 1)?;
        if name.id.as_str() == "Annotated" {
            for qualifier in metadata {
                self.io_qualifier(qualifier, ctx, &mut result.attributes)?;
            }
        } else {
            let [value] = metadata else {
                return Err(self.error(e, ctx, "builtin/location注解需要且仅接受类型与一个值"));
            };
            let binding = if name.id.as_str() == "builtin" {
                IOBinding::Builtin(self.io_identifier(value, ctx)?)
            } else {
                IOBinding::Location(self.declaration_u32(value, ctx)?)
            };
            if result.attributes.binding.replace(binding).is_some() {
                return Err(self.error(e, ctx, "IO绑定属性重复"));
            }
        }
        Ok(result)
    }
    fn io_identifier(&self, e: &ast::Expr, ctx: &Context) -> Result<String> {
        let value = self.declaration_string(e, ctx)?;
        if value.is_empty()
            || !value
                .bytes()
                .enumerate()
                .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
        {
            return Err(self.error(e, ctx, "builtin名称必须为ASCII标识符，不能嵌入WGSL文本"));
        }
        Ok(value.into())
    }
    fn io_qualifier(&self, e: &ast::Expr, ctx: &Context, attrs: &mut IOAttributes) -> Result<()> {
        let ast::Expr::Call(call) = e else {
            return Err(self.error(e, ctx, "Annotated属性必须使用静态属性构造"));
        };
        let ast::Expr::Name(name) = call.func.as_ref() else {
            return Err(self.error(e, ctx, "未知IO属性"));
        };
        if !call.keywords.is_empty() {
            return Err(self.error(e, ctx, "IO属性使用静态位置参数"));
        }
        let args = call.args.as_slice();
        match name.id.as_str() {
            "builtin" | "location" => {
                let [value] = args else {
                    return Err(self.error(e, ctx, "绑定属性需要一个参数"));
                };
                let b = if name.id.as_str() == "builtin" {
                    IOBinding::Builtin(self.io_identifier(value, ctx)?)
                } else {
                    IOBinding::Location(self.declaration_u32(value, ctx)?)
                };
                if attrs.binding.replace(b).is_some() {
                    return Err(self.error(e, ctx, "IO绑定属性重复"));
                }
            }
            "interpolate" => {
                let (kind, sampling) = match args {
                    [a] => (a, None),
                    [a, b] => (a, Some(b)),
                    _ => return Err(self.error(e, ctx, "interpolate接受类型及可选sampling")),
                };
                let kind = self.declaration_string(kind, ctx)?;
                if !matches!(kind, "perspective" | "linear" | "flat") {
                    return Err(self.error(e, ctx, "未知interpolation类型"));
                }
                let sampling = sampling
                    .map(|s| self.declaration_string(s, ctx))
                    .transpose()?;
                if sampling.is_some_and(|s| {
                    !matches!(s, "center" | "centroid" | "sample" | "first" | "either")
                }) {
                    return Err(self.error(e, ctx, "未知interpolation sampling"));
                }
                if attrs
                    .interpolation
                    .replace((kind.into(), sampling.map(str::to_string)))
                    .is_some()
                {
                    return Err(self.error(e, ctx, "interpolate属性重复"));
                }
            }
            "invariant" => {
                if !args.is_empty() || attrs.invariant {
                    return Err(self.error(e, ctx, "invariant无参且不能重复"));
                }
                attrs.invariant = true;
            }
            "blend_src" | "align" | "size" => {
                let [value] = args else {
                    return Err(self.error(e, ctx, "数值IO属性需要一个静态u32"));
                };
                let value = self.declaration_u32(value, ctx)?;
                let slot = match name.id.as_str() {
                    "blend_src" => &mut attrs.blend_src,
                    "align" => &mut attrs.align,
                    _ => &mut attrs.size,
                };
                if slot.replace(value).is_some() {
                    return Err(self.error(e, ctx, "数值IO属性重复"));
                }
            }
            _ => return Err(self.error(e, ctx, "未知IO/布局属性")),
        }
        Ok(())
    }
}
