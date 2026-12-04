//! 打包/解包仅声明异构重载；位布局、半精度和常量求值只有共同Naga一个Owner。
use super::*;
impl Compiler<'_> {
    pub(super) fn packing_math(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: &[Value],
    ) -> Option<Result<Value>> {
        let u32 = Ty::Scalar(Scalar::U32);
        if matches!(name, "dot4I8Packed" | "dot4U8Packed") {
            return Some((|| {
                let [a, b] = values else {
                    return Err(self.error(call, ctx, "packed dot需要两个u32标量"));
                };
                if a.ty != u32 || b.ty != u32 {
                    return Err(self.error(call, ctx, "packed dot需要严格匹配的两个u32标量"));
                }
                let ret = if name == "dot4I8Packed" {
                    Ty::Scalar(Scalar::I32)
                } else {
                    u32
                };
                Ok(native_value(name, values, ret))
            })());
        }
        let (arg, ret) = match name {
            "pack4x8snorm" | "pack4x8unorm" => (Ty::Vector(Scalar::F32, 4), u32),
            "pack2x16snorm" | "pack2x16unorm" | "pack2x16float" => {
                (Ty::Vector(Scalar::F32, 2), u32)
            }
            "pack4xI8" | "pack4xI8Clamp" => (Ty::Vector(Scalar::I32, 4), u32),
            "pack4xU8" | "pack4xU8Clamp" => (Ty::Vector(Scalar::U32, 4), u32),
            "unpack4x8snorm" | "unpack4x8unorm" => (u32, Ty::Vector(Scalar::F32, 4)),
            "unpack2x16snorm" | "unpack2x16unorm" | "unpack2x16float" => {
                (u32, Ty::Vector(Scalar::F32, 2))
            }
            "unpack4xI8" => (u32, Ty::Vector(Scalar::I32, 4)),
            "unpack4xU8" => (u32, Ty::Vector(Scalar::U32, 4)),
            _ => return None,
        };
        Some((|| {
            if values.len() != 1 || values[0].ty != arg {
                return Err(self.error(
                    call,
                    ctx,
                    format!("{name}需要一个严格匹配的{}参数", arg.wgsl()),
                ));
            }
            Ok(native_value(name, values, ret))
        })())
    }
}
