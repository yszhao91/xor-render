//! glTF合法采样模式逐项保真；缺省沿现有线性mip/Repeat，不改变图片角色键。
use crate::{
    TextureAddressMode as A, TextureMagFilter as Mag, TextureMinFilter as Min,
    TextureSamplerDescriptor,
};
pub(super) fn descriptor(s: gltf::texture::Sampler<'_>) -> TextureSamplerDescriptor {
    use gltf::texture::{MagFilter, MinFilter, WrappingMode};
    let wrap = |w| match w {
        WrappingMode::Repeat => A::Repeat,
        WrappingMode::ClampToEdge => A::ClampToEdge,
        WrappingMode::MirroredRepeat => A::MirrorRepeat,
    };
    TextureSamplerDescriptor {
        wrap_s: wrap(s.wrap_s()),
        wrap_t: wrap(s.wrap_t()),
        mag_filter: match s.mag_filter().unwrap_or(MagFilter::Linear) {
            MagFilter::Nearest => Mag::Nearest,
            MagFilter::Linear => Mag::Linear,
        },
        min_filter: match s.min_filter().unwrap_or(MinFilter::LinearMipmapLinear) {
            MinFilter::Nearest => Min::Nearest,
            MinFilter::Linear => Min::Linear,
            MinFilter::NearestMipmapNearest => Min::NearestMipmapNearest,
            MinFilter::LinearMipmapNearest => Min::LinearMipmapNearest,
            MinFilter::NearestMipmapLinear => Min::NearestMipmapLinear,
            MinFilter::LinearMipmapLinear => Min::LinearMipmapLinear,
        },
    }
}
