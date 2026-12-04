//! ABI固定：选择7Storage+16B，Raster group3引用+base，HZB单source/单target+32B。
fn buffer(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BufferBindingType,
    bytes: u64,
    dynamic: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: dynamic,
            min_binding_size: wgpu::BufferSize::new(bytes),
        },
        count: None,
    }
}

pub(super) fn selection(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    // 真实Meta行与GPU四表共享ABI，不能保留旧16B布局通过CPU语法验证后在设备上失败。
    let minimums = [
        8,
        32,
        16,
        crate::canvas_wgpu::scene::gpu_scene::TABLE_STRIDES[3],
        crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
        4,
        20,
    ];
    let mut entries: Vec<_> = minimums
        .into_iter()
        .enumerate()
        .map(|(binding, bytes)| {
            buffer(
                binding as u32,
                wgpu::ShaderStages::COMPUTE,
                wgpu::BufferBindingType::Storage {
                    read_only: binding < 5,
                },
                bytes,
                false,
            )
        })
        .collect();
    entries.push(buffer(
        7,
        wgpu::ShaderStages::COMPUTE,
        wgpu::BufferBindingType::Uniform,
        16,
        false,
    ));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("HZB seed选择ABI"),
        entries: &entries,
    })
}

pub(super) fn draw(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("HZB实际选出引用Raster ABI"),
        entries: &[
            buffer(
                0,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                4,
                false,
            ),
            buffer(
                1,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Uniform,
                16,
                true,
            ),
        ],
    })
}

pub(super) fn pyramid(device: &wgpu::Device, depth_source: bool) -> wgpu::BindGroupLayout {
    let texture = wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: if depth_source {
                wgpu::TextureSampleType::Depth
            } else {
                wgpu::TextureSampleType::Float { filterable: false }
            },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("HZB实际单mip compute ABI"),
        entries: &[
            texture,
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::R32Float,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            },
            buffer(
                2,
                wgpu::ShaderStages::COMPUTE,
                wgpu::BufferBindingType::Uniform,
                32,
                true,
            ),
        ],
    })
}
