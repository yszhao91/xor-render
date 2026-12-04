//! 只给实际Control族增加稀疏slot52；NoControl不调用本入口、不新增fallback。
pub(in crate::canvas_wgpu::scene) fn layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 52,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
pub(in crate::canvas_wgpu::scene) fn entry(
    owner: &super::ControlTextureOwner,
) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding: 52,
        resource: wgpu::BindingResource::TextureView(&owner.view),
    }
}
