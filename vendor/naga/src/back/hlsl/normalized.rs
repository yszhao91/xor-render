//! normalized pack不能委托HLSL round：负半格的ties-even不等于WGSL floor(0.5+x)。
use super::{BackendResult, Writer};
use crate::{back::FunctionCtx, proc::NormalizedPack, Expression, Handle, Module};
use core::fmt;
impl<W: fmt::Write> Writer<'_, W> {
    pub(super) fn write_normalized_pack(
        &mut self,
        module: &Module,
        arg: Handle<Expression>,
        context: &FunctionCtx<'_>,
        spec: NormalizedPack,
    ) -> BackendResult {
        // 原need_bake_expressions保留四重载，实参仍只计算一次；本方法只读取其既有值。
        write!(self.out, "(")?;
        for component in 0..spec.lanes() {
            if component != 0 {
                write!(self.out, " | ")?;
            }
            write!(self.out, "(uint(int(floor(0.5 + clamp(")?;
            self.write_expr(module, arg, context)?;
            write!(
                self.out,
                "[{component}], {lower:.1}, 1.0) * {scale}.0)) & {mask}) << {shift})",
                lower = spec.lower(),
                scale = spec.scale(),
                mask = spec.mask(),
                shift = component * spec.bits
            )?;
        }
        write!(self.out, ")")?;
        Ok(())
    }
}
