//! 显式WGSL normalized pack：不用GLSL.std.450 Pack的实现相关半格舍入。
use super::{Block, BlockContext, Instruction, NumericType};
use crate::{proc::NormalizedPack, Literal, Scalar};
use spirv::{GlslStd450Op as G, Op, Word};
impl BlockContext<'_> {
    pub(super) fn write_normalized_pack(
        &mut self,
        block: &mut Block,
        result_type: Word,
        argument: Word,
        result: Word,
        spec: NormalizedPack,
    ) -> Instruction {
        let float_type = self.get_numeric_type_id(NumericType::Scalar(Scalar::F32));
        let signed_type = self.get_numeric_type_id(NumericType::Scalar(Scalar::I32));
        let constants = [spec.lower(), 1.0, spec.scale() as f32, 0.5]
            .map(|x| self.writer.get_constant_scalar(Literal::F32(x)));
        let count = self.writer.get_constant_scalar(Literal::U32(spec.bits));
        let mut packed = self.writer.get_constant_scalar(Literal::U32(0));
        let last = spec.lanes() - 1;
        for component in 0..spec.lanes() {
            // argument是原已求值的SSA id；不会重复执行纹理/原子/用户helper。
            let extracted = self.gen_id();
            block.body.push(Instruction::binary(
                Op::CompositeExtract,
                float_type,
                extracted,
                argument,
                component,
            ));
            let clamped = self.gen_id();
            block.body.push(Instruction::ext_inst_gl_op(
                self.writer.gl450_ext_inst_id,
                G::FClamp,
                float_type,
                clamped,
                &[extracted, constants[0], constants[1]],
            ));
            let product = self.gen_id();
            block.body.push(Instruction::binary(
                Op::FMul,
                float_type,
                product,
                clamped,
                constants[2],
            ));
            let biased = self.gen_id();
            block.body.push(Instruction::binary(
                Op::FAdd,
                float_type,
                biased,
                product,
                constants[3],
            ));
            let floored = self.gen_id();
            block.body.push(Instruction::ext_inst_gl_op(
                self.writer.gl450_ext_inst_id,
                G::Floor,
                float_type,
                floored,
                &[biased],
            ));
            // 两种规范范围都落在i32；先FToS再位解释，负通道不错误走FToU。
            let integer = self.gen_id();
            block.body.push(Instruction::unary(
                Op::ConvertFToS,
                signed_type,
                integer,
                floored,
            ));
            let unsigned = self.gen_id();
            block.body.push(Instruction::unary(
                Op::Bitcast,
                result_type,
                unsigned,
                integer,
            ));
            let offset = self
                .writer
                .get_constant_scalar(Literal::U32(component * spec.bits));
            let next = if component == last {
                result
            } else {
                self.gen_id()
            };
            // 原BitFieldInsert核精确掩去高位，按低分量在低位的原位序组合；不要求Int8能力。
            let instruction = Instruction::quaternary(
                Op::BitFieldInsert,
                result_type,
                next,
                packed,
                unsigned,
                offset,
                count,
            );
            if component == last {
                return instruction;
            }
            block.body.push(instruction);
            packed = next;
        }
        unreachable!("NormalizedPack只产生2或4个已验证分量")
    }
}
