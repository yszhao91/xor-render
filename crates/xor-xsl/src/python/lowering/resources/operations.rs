//! 完整基线纹理操作从有限语义目录发射；运行参数只求值一次，constexpr槽不洗成runtime let。
use super::super::*;
use super::sampling::Sampling;
use naga::{ImageClass as C, ImageDimension as D, StorageAccess as A};
#[derive(Clone, Copy)]
pub(super) enum Operation {
    Sample(Sampling),
    Load,
    Store,
    Dimensions,
    Layers,
    Levels,
    Samples,
}
pub(super) fn lookup(name: &str) -> Option<(Operation, &'static str)> {
    use Operation::*;
    use Sampling::*;
    Some(match name {
        "texture_sample" => (Sample(Basic), "textureSample"),
        "texture_sample_bias" => (Sample(Bias), "textureSampleBias"),
        "texture_sample_grad" => (Sample(Grad), "textureSampleGrad"),
        "texture_sample_level" => (Sample(Level), "textureSampleLevel"),
        "texture_sample_compare" => (Sample(Compare), "textureSampleCompare"),
        "texture_sample_compare_level" => (Sample(CompareLevel), "textureSampleCompareLevel"),
        "texture_sample_base_clamp_to_edge" => (Sample(BaseClamp), "textureSampleBaseClampToEdge"),
        "texture_gather" => (Sample(Gather), "textureGather"),
        "texture_gather_compare" => (Sample(GatherCompare), "textureGatherCompare"),
        "texture_load" => (Load, "textureLoad"),
        "texture_store" => (Store, "textureStore"),
        "texture_dimensions" => (Dimensions, "textureDimensions"),
        "texture_num_layers" => (Layers, "textureNumLayers"),
        "texture_num_levels" => (Levels, "textureNumLevels"),
        "texture_num_samples" => (Samples, "textureNumSamples"),
        _ => return None,
    })
}
impl Compiler<'_> {
    pub(in crate::python::lowering) fn module_resource_call(
        &mut self,
        call: &ast::ExprCall,
        ctx: &mut Context,
        name: &str,
    ) -> Result<Option<Value>> {
        let Some((operation, wgsl)) = lookup(name) else {
            return Ok(None);
        };
        if self.target != LoweringTarget::Module || ctx.constant {
            return Err(self.error(
                call,
                ctx,
                "通用纹理操作只允许Module运行期；Surface使用XMT语义资源",
            ));
        }
        if !call.keywords.is_empty() {
            return Err(self.error(call, ctx, "纹理操作按WGSL重载顺序使用位置参数"));
        }
        let first = call
            .args
            .first()
            .ok_or_else(|| self.error(call, ctx, "纹理操作缺少资源参数"))?;
        let first_resource = if let ast::Expr::Name(n) = first {
            matches!(self.read_name(n, ctx).map(|v| v.ty), Ok(Ty::Resource(_)))
        } else {
            false
        };
        let texture_index = usize::from(
            matches!(operation, Operation::Sample(Sampling::Gather)) && !first_resource,
        );
        let expression = call
            .args
            .get(texture_index)
            .ok_or_else(|| self.error(call, ctx, "纹理操作缺少handle"))?;
        let ast::Expr::Name(n) = expression else {
            return Err(self.error(
                expression,
                ctx,
                "texture handle必须是已声明binding或helper参数",
            ));
        };
        let Value {
            ty: Ty::Resource(texture),
            ..
        } = self.read_name(n, ctx)?
        else {
            return Err(self.error(expression, ctx, "操作参数不是texture handle"));
        };
        if !matches!(texture, ResourceTy::Image { .. }) {
            return Err(self.error(expression, ctx, "操作需要texture而非sampler"));
        }
        let (returned, constant_slots) = match operation {
            Operation::Sample(kind) => {
                self.sample_contract(call, ctx, &texture, kind, texture_index)?
            }
            _ => (
                self.texture_access_contract(call, ctx, &texture, operation)?,
                Vec::new(),
            ),
        };
        let mut values = Vec::new();
        for (index, argument) in call.args.iter().enumerate() {
            let value = if constant_slots.contains(&index) {
                let mut constant = Context {
                    constant: true,
                    standard: ctx.standard,
                    ..Default::default()
                };
                let value = self.expr(argument, &mut constant)?;
                if !constant.lines.is_empty() {
                    return Err(self.error(
                        argument,
                        ctx,
                        "纹理offset/component必须是定义期常量表达式",
                    ));
                }
                value
            } else {
                self.expr(argument, ctx)?
            };
            values.push(value);
        }
        let code = format!(
            "{wgsl}({})",
            values
                .iter()
                .map(|v| v.code.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
        if returned == Ty::Void {
            self.emit(ctx, call, format!("{code};"));
            return Ok(Some(Value::new("", Ty::Void)));
        }
        let result = self.fresh();
        self.emit(ctx, call, format!("let {result} = {code};"));
        Ok(Some(Value::new(result, returned)))
    }
    fn texture_access_contract(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        texture: &ResourceTy,
        op: Operation,
    ) -> Result<Ty> {
        let ResourceTy::Image {
            dim,
            arrayed,
            class,
        } = texture
        else {
            return Err(self.error(call, ctx, "需要texture handle"));
        };
        let count = call.args.len();
        let array = usize::from(*arrayed);
        let multi = matches!(
            class,
            C::Sampled { multi: true, .. } | C::Depth { multi: true }
        );
        let storage = matches!(class, C::Storage { .. });
        match op {
            Operation::Dimensions => {
                let max = if multi || storage || *class == C::External {
                    1
                } else {
                    2
                };
                if !(1..=max).contains(&count) {
                    return Err(self.error(call, ctx, "texture_dimensions参数数目与资源类别不符"));
                }
                let width = if *dim == D::Cube {
                    2
                } else {
                    texture.coordinate_width()
                };
                Ok(if width == 1 {
                    Ty::Scalar(Scalar::U32)
                } else {
                    Ty::Vector(Scalar::U32, width)
                })
            }
            Operation::Layers if count == 1 && *arrayed => Ok(Ty::Scalar(Scalar::U32)),
            Operation::Levels if count == 1 && !multi && !storage && *class != C::External => {
                Ok(Ty::Scalar(Scalar::U32))
            }
            Operation::Samples if count == 1 && multi => Ok(Ty::Scalar(Scalar::U32)),
            Operation::Load => {
                if *dim == D::Cube {
                    return Err(self.error(call, ctx, "WGSL不提供Cube textureLoad"));
                }
                if matches!(class,C::Storage{access,..} if !access.contains(A::LOAD)) {
                    return Err(self.error(call, ctx, "write-only storage texture不能Load"));
                }
                let expected = 2 + array + usize::from(!storage && *class != C::External);
                if count != expected {
                    return Err(self.error(
                        call,
                        ctx,
                        "texture_load坐标/array层/level或sample参数数量错误",
                    ));
                }
                Ok(texture.texel())
            }
            Operation::Store => {
                if !matches!(class,C::Storage{access,..}if access.contains(A::STORE)) {
                    return Err(self.error(call, ctx, "texture_store需要可写storage texture"));
                }
                if count != 3 + array {
                    return Err(self.error(
                        call,
                        ctx,
                        "texture_store需要坐标、可选array层及typed texel",
                    ));
                }
                Ok(Ty::Void)
            }
            _ => Err(self.error(call, ctx, "查询操作与texture类别或参数数量不匹配")),
        }
    }
}
