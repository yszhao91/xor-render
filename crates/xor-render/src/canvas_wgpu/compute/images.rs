//! 真实图像形状与视图资格；不冒充持久TexturePayload已有volume支持。
mod descriptor;
pub(in crate::canvas_wgpu) use descriptor::TextureDescriptor;
mod format;
mod gpu;
mod layout;
mod read;
mod sampler;
pub(super) use sampler::create as create_sampler;
mod shape;
#[cfg(test)]
mod tests;
mod view;
pub(super) use gpu::{ImageOwners, ImageReservations};
pub(in crate::canvas_wgpu) use layout::texture_binding_type;
pub(super) use layout::{binding_type, validate_pairs};
pub(super) use read::{from_ranges as read_ranges, reads, ImageRead};
pub(super) use shape::{ImageShapes, TextureShape};
pub(super) use view::{overlap as views_overlap, validate as validate_view};
