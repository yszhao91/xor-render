//! 仅受控FS合同的实际GPU输入，独立于production fit；所有raw owner保持到回读结束。
use super::*;
use crate::canvas_wgpu::scene::shadow_cascades::ShadowCsmParams;
use wgpu::util::DeviceExt;
pub(super) struct ReceiverInputs {
    pub(super) texture: wgpu::Texture,
    pub(super) groups: [wgpu::BindGroup; 2],
    pub(super) layouts: [wgpu::BindGroupLayout; 2],
    pub(super) shader: wgpu::ShaderModule,
    // BG并不替代显式测试输入owner；不冒称这些诊断对象属于生产target账本。
    _uniforms: [wgpu::Buffer; 2],
    _sampler: wgpu::Sampler,
}
impl ReceiverInputs {
    pub(super) fn new(device: &wgpu::Device, cascades: u32, variant: &str) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CSM受控常量Depth数组"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: cascades,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let mut scene = [0u32; crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE as usize / 4];
        scene[96] = 1.0f32.to_bits(); // 原shadow_params.x偏移，无主图材质/灯的旁路。
                                      // 受控列矩阵直接写冻结黄金，避免依赖生产fit或额外数学crate。
        let matrix = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 0.01, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let bias = match variant {
            "receiver-bias" => [0.5, 0.01, 0.0, 2.0],
            "normal-bias" => [0.5, 0.01, 4.0, 0.0],
            _ => [0.5, 0.01, 0.0, 0.0],
        };
        let params = ShadowCsmParams {
            light_view_projections: [matrix; 4],
            split_far: if cascades == 2 {
                [20.0, 40.0, 40.0, 40.0]
            } else {
                [10.0, 20.0, 30.0, 40.0]
            },
            blend_start: if cascades == 2 {
                [18.0, 40.0, 40.0, 40.0]
            } else {
                [8.0, 18.0, 28.0, 40.0]
            },
            bias_texel: [bias; 4],
            camera_forward: [0.0, 0.0, 1.0, 0.0],
            fade: [40.0, 30.0, 1.0, 0.0],
            counts: [cascades, 4, 0, 0],
        };
        let uniforms = [bytemuck::cast_slice(&scene), bytemuck::bytes_of(&params)].map(|bytes| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let gather = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layouts = [
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[uniform_entry(
                    0,
                    crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE,
                )],
            }),
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        count: None,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        count: None,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        count: None,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    },
                    uniform_entry(7, 400),
                ],
            }),
        ];
        let groups = [
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layouts[0],
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms[0].as_entire_binding(),
                }],
            }),
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layouts[1],
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&gather),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: uniforms[1].as_entire_binding(),
                    },
                ],
            }),
        ];
        let source = encoding::source(variant);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("同生产CSM函数受控入口"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        Self {
            texture,
            groups,
            layouts,
            shader,
            _uniforms: uniforms,
            _sampler: sampler,
        }
    }
}
fn uniform_entry(binding: u32, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        count: None,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(size),
        },
    }
}
