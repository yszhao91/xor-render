//! Native binary16 只做位解释和整数拼接，SM 6.2 的 half 不走浮点量化。
use super::{help::WrappedMath, BackendResult, Error, ShaderModel, WrappedType, Writer};
use crate::{MathFunction, Scalar};
use core::fmt;

pub(crate) const TO_HALF: &str = "naga_bitcast_to_f16";
pub(crate) const FROM_HALF: &str = "naga_bitcast_from_f16";

impl<W: fmt::Write> Writer<'_, W> {
    pub(super) fn write_half_bitcast(
        &mut self,
        fun: MathFunction,
        components: Option<u32>,
    ) -> BackendResult {
        if self.options.shader_model < ShaderModel::V6_2 {
            return Err(Error::ShaderModelTooLow(
                "native binary16 bitcast".into(),
                ShaderModel::V6_2,
            ));
        }
        if !self.wrapped.insert(WrappedType::Math(WrappedMath {
            fun,
            scalar: Scalar::F16,
            components,
        })) {
            return Ok(());
        }

        if fun == MathFunction::BitcastToF16 {
            let (result, input, words): (_, _, &[&str]) = match components {
                None => ("half2", "uint", &["arg"]),
                Some(2) => ("half4", "uint2", &["arg.x", "arg.y"]),
                _ => unreachable!("validated bitcast words"),
            };
            writeln!(self.out, "{result} {TO_HALF}({input} arg) {{")?;
            write!(self.out, "    return {result}(")?;
            for (index, word) in words.iter().enumerate() {
                if index != 0 {
                    write!(self.out, ", ")?;
                }
                write!(
                    self.out,
                    "asfloat16(uint16_t({word} & 0xffffu)), asfloat16(uint16_t({word} >> 16u))"
                )?;
            }
            writeln!(self.out, ");\n}}\n")?;
        } else {
            let (result, input, pairs): (_, _, &[(&str, &str)]) = match components {
                Some(2) => ("uint", "half2", &[("x", "y")]),
                Some(4) => ("uint2", "half4", &[("x", "y"), ("z", "w")]),
                _ => unreachable!("validated half pairs"),
            };
            writeln!(self.out, "{result} {FROM_HALF}({input} arg) {{")?;
            if pairs.len() == 2 {
                write!(self.out, "    return uint2(")?;
            } else {
                write!(self.out, "    return ")?;
            }
            for (index, (lo, hi)) in pairs.iter().enumerate() {
                if index != 0 {
                    write!(self.out, ", ")?;
                }
                write!(
                    self.out,
                    "(uint(asuint16(arg.{lo})) | (uint(asuint16(arg.{hi})) << 16u))"
                )?;
            }
            if pairs.len() == 2 {
                write!(self.out, ")")?;
            }
            writeln!(self.out, ";\n}}\n")?;
        }
        Ok(())
    }
}
