//! WGSL normalized通道布局的唯一规格目录；pack/unpack常量和各后端共享bits/scale/signed。
/// 输入已经Naga验证为对应vec2/4<f32>；动态NaN仍沿原有限数学合同，不新增作者拒绝。
#[derive(Clone, Copy)]
pub(crate) struct NormalizedPack {
    pub(crate) bits: u32,
    pub(crate) signed: bool,
}
impl NormalizedPack {
    pub(crate) const fn from_math(fun: crate::MathFunction) -> Option<Self> {
        use crate::MathFunction as M;
        match fun {
            M::Pack4x8snorm | M::Unpack4x8snorm => Some(Self {
                bits: 8,
                signed: true,
            }),
            M::Pack4x8unorm | M::Unpack4x8unorm => Some(Self {
                bits: 8,
                signed: false,
            }),
            M::Pack2x16snorm | M::Unpack2x16snorm => Some(Self {
                bits: 16,
                signed: true,
            }),
            M::Pack2x16unorm | M::Unpack2x16unorm => Some(Self {
                bits: 16,
                signed: false,
            }),
            _ => None,
        }
    }
    pub(crate) const fn lanes(self) -> u32 {
        32 / self.bits
    }
    pub(crate) const fn mask(self) -> u32 {
        (1u32 << self.bits) - 1
    }
    pub(crate) const fn scale(self) -> u32 {
        if self.signed {
            self.mask() >> 1
        } else {
            self.mask()
        }
    }
    pub(crate) const fn lower(self) -> f32 {
        if self.signed {
            -1.0
        } else {
            0.0
        }
    }
}
