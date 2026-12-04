//! 采样形状/返回值与constexpr槽统一解释；实际WGSL重载与stage最后由Naga确认。
use super::super::*;
use naga::{ImageClass as C, ImageDimension as D};
#[derive(Clone, Copy)]
pub(super) enum Sampling {
    Basic,
    Bias,
    Grad,
    Level,
    Compare,
    CompareLevel,
    BaseClamp,
    Gather,
    GatherCompare,
}
impl Compiler<'_> {
    pub(super) fn sample_contract(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        texture: &ResourceTy,
        kind: Sampling,
        texture_index: usize,
    ) -> Result<(Ty, Vec<usize>)> {
        use Sampling::*;
        let ResourceTy::Image {
            dim,
            arrayed,
            class,
        } = texture
        else {
            return Err(self.error(call, ctx, "采样需要texture"));
        };
        if matches!(
            class,
            C::Storage { .. } | C::Sampled { multi: true, .. } | C::Depth { multi: true }
        ) {
            return Err(self.error(call, ctx, "storage/multisampled texture不能用sampler采样"));
        }
        let comparison = matches!(kind, Compare | CompareLevel | GatherCompare);
        if comparison && !matches!(class, C::Depth { .. }) {
            return Err(self.error(call, ctx, "comparison采样需要depth texture"));
        }
        let sampler = call
            .args
            .get(texture_index + 1)
            .ok_or_else(|| self.error(call, ctx, "采样缺少sampler"))?;
        let ast::Expr::Name(sampler) = sampler else {
            return Err(self.error(sampler, ctx, "sampler必须是binding或helper参数"));
        };
        if !matches!(self.read_name(sampler,ctx)?.ty,Ty::Resource(ResourceTy::Sampler{comparison:c})if c==comparison)
        {
            return Err(self.error(sampler, ctx, "sampler与比较采样类别不匹配"));
        }
        let array = usize::from(*arrayed);
        let extra = match kind {
            Bias | Level | Compare | CompareLevel | GatherCompare => 1,
            Grad => 2,
            _ => 0,
        };
        let minimum = texture_index + 3 + array + extra;
        let offset_allowed = !matches!(kind, BaseClamp) && *dim != D::Cube;
        if call.args.len() != minimum && !(offset_allowed && call.args.len() == minimum + 1) {
            return Err(self.error(call, ctx, "采样坐标/层/梯度/LOD/compare/offset参数数量错误"));
        }
        if *class == C::External && !matches!(kind, BaseClamp) {
            return Err(self.error(call, ctx, "external texture只支持base-clamp采样或Load"));
        }
        if matches!(kind, BaseClamp) && (*dim != D::D2 || *arrayed) {
            return Err(self.error(call, ctx, "base-clamp只支持2D/external纹理"));
        }
        let mut constant = Vec::new();
        if texture_index == 1 {
            constant.push(0);
        }
        if call.args.len() == minimum + 1 {
            constant.push(minimum);
        }
        let returned = if matches!(kind, Gather | GatherCompare) {
            let t = texture.texel();
            Ty::Vector(t.scalar().unwrap_or(Scalar::F32), 4)
        } else {
            texture.texel()
        };
        Ok((returned, constant))
    }
}
