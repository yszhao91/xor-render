//! HLSL ldexp先算exp2会使合法k128伪溢出；同原WrappedMath生成一次有类型helper。
use super::{help::WrappedMath, writer::LDEXP_FUNCTION, BackendResult, WrappedType, Writer};
use crate::{MathFunction, Module, Scalar, TypeInner, VectorSize};
use core::fmt;
impl<W: fmt::Write> Writer<'_, W> {
    pub(super) fn write_ldexp_function(
        &mut self,
        module: &Module,
        arg_type: &TypeInner,
    ) -> BackendResult {
        let scalar = arg_type.scalar().unwrap();
        let split_exponent = if scalar == Scalar::F16 { 15 } else { 127 };
        let wrapped = WrappedMath {
            fun: MathFunction::Ldexp,
            scalar,
            components: arg_type.components(),
        };
        if !self.wrapped.insert(WrappedType::Math(wrapped)) {
            return Ok(());
        }
        let (exponent_type, lanes): (TypeInner, &[&str]) = match *arg_type {
            TypeInner::Scalar(_) => (TypeInner::Scalar(Scalar::I32), &[""]),
            TypeInner::Vector { size, .. } => {
                let lanes: &[&str] = match size {
                    VectorSize::Bi => &[".x", ".y"],
                    VectorSize::Tri => &[".x", ".y", ".z"],
                    VectorSize::Quad => &[".x", ".y", ".z", ".w"],
                };
                (
                    TypeInner::Vector {
                        size,
                        scalar: Scalar::I32,
                    },
                    lanes,
                )
            }
            _ => unreachable!("validated ldexp requires a scalar or vector"),
        };
        self.write_value_type(module, arg_type)?;
        write!(self.out, " {LDEXP_FUNCTION}(")?;
        self.write_value_type(module, arg_type)?;
        write!(self.out, " value, ")?;
        self.write_value_type(module, &exponent_type)?;
        writeln!(self.out, " exponent) {{")?;
        write!(self.out, "    precise ")?;
        self.write_value_type(module, arg_type)?;
        writeln!(self.out, " result;")?;
        for (lane, suffix) in lanes.iter().enumerate() {
            // min只收上界，无指数取负/减法；i32MIN仍沿原intrinsic产生允许的零。
            // 半精度用无损 float 输入，保证计算 2^16 的中间值不会溢出。
            if scalar == Scalar::F16 {
                writeln!(self.out,"    precise float scaled_{lane} = ldexp(float(value{suffix}), min(exponent{suffix}, {split_exponent}));")?;
            } else {
                writeln!(self.out,"    precise float scaled_{lane} = ldexp(value{suffix}, min(exponent{suffix}, {split_exponent}));")?;
            }
            // precise覆盖两个乘法，防DXC/driver合并为value*2^128而再次产生Inf/NaN。
            // 标量分量条件兼容HLSL2018/2021，不引入vector短路条件或ShaderModel新资格。
            writeln!(
                self.out,
                "    result{suffix} = scaled_{lane} * ((exponent{suffix} > {split_exponent}) ? 2.0 : 1.0);"
            )?;
        }
        writeln!(
            self.out,
            "    return result;
}}
"
        )?;
        Ok(())
    }
}
