//! 命名参数唯一GPU银行；冷布局、物理资源与绑定各自有叶，复用原材质账本。
mod layout;
mod owner;
pub(in crate::canvas_wgpu::scene) use layout::{BindingKey, key, prepare_mesh};
pub(in crate::canvas_wgpu::scene) use owner::layout_entry;
pub(super) use owner::{BankOwner, BankPlan};

pub(super) type Buffers<'a> = (
    &'a wgpu::Buffer,
    &'a super::sampling::SamplingOwner,
    &'a BankOwner,
    [u32; 4],
);

#[cfg(test)]
mod tests;
