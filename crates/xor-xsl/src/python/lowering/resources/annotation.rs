//! handle类型注解只接收有限类型生成器和静态枚举，不执行Python。
use super::super::*;
use naga::{ImageClass as C, ImageDimension as D, StorageAccess as A};
impl Compiler<'_> {
    pub(in crate::python::lowering) fn resource_annotation(
        &self,
        e: &ast::Expr,
        ctx: &Context,
    ) -> Result<Option<Ty>> {
        let (name, args) = match e {
            ast::Expr::Name(n) => (n.id.as_str(), Vec::new()),
            ast::Expr::Subscript(s) => {
                let ast::Expr::Name(n) = s.value.as_ref() else {
                    return Ok(None);
                };
                let args = if let ast::Expr::Tuple(t) = s.slice.as_ref() {
                    t.elts.iter().collect()
                } else {
                    vec![s.slice.as_ref()]
                };
                (n.id.as_str(), args)
            }
            _ => return Ok(None),
        };
        if !name.starts_with("texture_") && !matches!(name, "sampler" | "sampler_comparison") {
            return Ok(None);
        }
        if self.target != LoweringTarget::Module {
            return Err(self.error(e, ctx, "通用资源handle只属于Module；Surface绑定归XMT"));
        }
        if matches!(name, "sampler" | "sampler_comparison") {
            if !args.is_empty() {
                return Err(self.error(e, ctx, "sampler类型不接受泛型参数"));
            }
            return Ok(Some(Ty::Resource(ResourceTy::Sampler {
                comparison: name == "sampler_comparison",
            })));
        }
        if name == "texture_external" {
            if !args.is_empty() {
                return Err(self.error(e, ctx, "texture_external不接受泛型参数"));
            }
            return Ok(Some(Ty::Resource(ResourceTy::Image {
                dim: D::D2,
                arrayed: false,
                class: C::External,
            })));
        }
        let (stem, kind) = if let Some(v) = name.strip_prefix("texture_storage_") {
            (v, 2)
        } else if let Some(v) = name.strip_prefix("texture_depth_") {
            (v, 1)
        } else {
            (name.strip_prefix("texture_").unwrap_or_default(), 0)
        };
        let (stem, multi) = stem
            .strip_prefix("multisampled_")
            .map_or((stem, false), |s| (s, true));
        let (shape, arrayed) = stem
            .strip_suffix("_array")
            .map_or((stem, false), |s| (s, true));
        let dim = match shape {
            "1d" => D::D1,
            "2d" => D::D2,
            "3d" => D::D3,
            "cube" => D::Cube,
            _ => return Err(self.error(e, ctx, "未知纹理维数类型")),
        };
        if (arrayed && !matches!(dim, D::D2 | D::Cube))
            || (multi && (dim != D::D2 || arrayed))
            || (kind == 1 && !matches!(dim, D::D2 | D::Cube))
            || (kind == 2 && (dim == D::Cube || multi))
        {
            return Err(self.error(e, ctx, "WGSL不存在此纹理维数/array/multisample组合"));
        }
        let class = match kind {
            0 => {
                let [ty] = args.as_slice() else {
                    return Err(self.error(e, ctx, "sampled纹理需要一个f32/i32/u32类型"));
                };
                let kind = match self.annotation(ty, ctx)? {
                    Ty::Scalar(Scalar::F32) => naga::ScalarKind::Float,
                    Ty::Scalar(Scalar::I32) => naga::ScalarKind::Sint,
                    Ty::Scalar(Scalar::U32) => naga::ScalarKind::Uint,
                    _ => return Err(self.error(e, ctx, "sampled纹理仅接受f32/i32/u32")),
                };
                C::Sampled { kind, multi }
            }
            1 => {
                if !args.is_empty() {
                    return Err(self.error(e, ctx, "depth纹理没有泛型参数"));
                }
                C::Depth { multi }
            }
            _ => {
                let [format, access] = args.as_slice() else {
                    return Err(self.error(e, ctx, "storage纹理需要格式与access静态字符串"));
                };
                let format = super::formats::parse(self.declaration_string(format, ctx)?)
                    .ok_or_else(|| self.error(e, ctx, "未知WGSL storage纹理格式"))?;
                let access = match self.declaration_string(access, ctx)? {
                    "read" => A::LOAD,
                    "write" => A::STORE,
                    "read_write" => A::LOAD | A::STORE,
                    _ => {
                        return Err(self.error(
                            e,
                            ctx,
                            "storage纹理access只能是read/write/read_write",
                        ));
                    }
                };
                C::Storage { format, access }
            }
        };
        Ok(Some(Ty::Resource(ResourceTy::Image {
            dim,
            arrayed,
            class,
        })))
    }
}
