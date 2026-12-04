//! 实际Core反射+wgpu保证格式的纯资格；GPU资格另由真实Host门验证。
use super::super::{layout, request, types::*};
use super::*;
fn shapes(r: &ComputeDispatchRequest) -> ImageShapes {
    ImageShapes::describe(
        r,
        &wgpu::Limits::default(),
        |f| f.guaranteed_format_features(wgpu::Features::empty()),
        true,
    )
    .unwrap()
}
fn core(src: &str) -> std::sync::Arc<xor_xsl::shader_module::CompiledShaderModule> {
    xor_xsl::shader_module::compile_shader_module(src, "image-host.wgsl", &Default::default())
        .unwrap()
}
fn view(d: ComputeTextureViewDimension, mip: u32) -> ComputeTextureView {
    ComputeTextureView {
        dimension: d,
        base_mip: mip,
        mip_count: 1,
        base_layer: 0,
        layer_count: 1,
    }
}
fn image(slot: u32, format: ComputeTextureFormat, extent: [u32; 3]) -> ComputeTextureInput {
    ComputeTextureInput {
        slot,
        dimension: ComputeTextureDimension::D3,
        format,
        extent,
        mips: vec![vec![]],
    }
}
#[test]
fn true_volume_rgba32uint_uses_official_block_size_and_pitched_readback() {
    let module=core("@group(0) @binding(0) var destination:texture_storage_3d<rgba32uint,write>; @compute @workgroup_size(1) fn main(){textureStore(destination,vec3i(0),vec4u(1));}");
    let (mut b, w) = layout::reflect(module.reflection(), &wgpu::Limits::default()).unwrap();
    let r = ComputeDispatchRequest {
        textures: vec![image(7, ComputeTextureFormat::Rgba32Uint, [3, 2, 2])],
        bindings: vec![ComputeBinding {
            group: 0,
            binding: 0,
            resource: ComputeBindingResource::Texture {
                texture_slot: 7,
                view: view(ComputeTextureViewDimension::D3, 0),
            },
        }],
        texture_readback: vec![ComputeTextureReadRange {
            texture_slot: 7,
            mip: 0,
            origin: [0; 3],
            extent: [3, 2, 2],
        }],
        workgroups: [1; 3],
        ..Default::default()
    };
    let images = shapes(&r);
    assert_eq!(images.bytes, 192);
    assert_eq!(images.textures[0].mips[0].pitch, 256);
    assert_eq!(images.textures[0].mips[0].upload_bytes, 1024);
    layout::qualify(&mut b, &layout::pairs(module.reflection()), &r, &images).unwrap();
    let plan = request::shape(&b, w, &r, &wgpu::Limits::default(), images).unwrap();
    assert_eq!(plan.readback_gpu_bytes, 1024);
    assert_eq!(plan.readback_cpu_bytes, 192);
    assert_eq!(plan.image_reads[0].row, 48);
}
fn nearest() -> ComputeSamplerInput {
    ComputeSamplerInput {
        slot: 2,
        address_u: ComputeAddressMode::ClampToEdge,
        address_v: ComputeAddressMode::ClampToEdge,
        address_w: ComputeAddressMode::ClampToEdge,
        mag_filter: ComputeFilterMode::Nearest,
        min_filter: ComputeFilterMode::Nearest,
        mipmap_filter: ComputeFilterMode::Nearest,
        lod_min: 0.,
        lod_max: 32.,
        anisotropy: 1,
    }
}
#[test]
fn actual_core_sampling_pair_keeps_float32_unfilterable_and_typed_layout_identity() {
    let module=core("@group(0) @binding(0) var tex:texture_2d<f32>; @group(0) @binding(1) var smp:sampler; @group(0) @binding(2) var<storage,read_write> destination:vec4f; @compute @workgroup_size(1) fn main(){destination=textureSampleLevel(tex,smp,vec2f(0.5),0.);}");
    let mut t = image(1, ComputeTextureFormat::R32Float, [1, 1, 1]);
    t.dimension = ComputeTextureDimension::D2;
    let mut r = ComputeDispatchRequest {
        buffers: vec![ComputeBufferInput {
            slot: 0,
            kind: ComputeBufferKind::Storage,
            size: 16,
            initial: vec![],
        }],
        textures: vec![t],
        samplers: vec![nearest()],
        bindings: vec![
            ComputeBinding {
                group: 0,
                binding: 0,
                resource: ComputeBindingResource::Texture {
                    texture_slot: 1,
                    view: view(ComputeTextureViewDimension::D2, 0),
                },
            },
            ComputeBinding {
                group: 0,
                binding: 1,
                resource: ComputeBindingResource::Sampler { sampler_slot: 2 },
            },
            ComputeBinding {
                group: 0,
                binding: 2,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: 0,
                    offset: 0,
                    size: 16,
                },
            },
        ],
        workgroups: [1; 3],
        ..Default::default()
    };
    let (mut b, _) = layout::reflect(module.reflection(), &wgpu::Limits::default()).unwrap();
    let pairs = layout::pairs(module.reflection());
    assert_eq!(pairs.len(), 1);
    layout::qualify(&mut b, &pairs, &r, &shapes(&r)).unwrap();
    let signature = layout::signature(&b).unwrap();
    // 与锁定wgpu-core29过滤资格表独立对照；整数gather也不允许Filtering sampler。
    for sample_type in [wgpu::TextureSampleType::Sint, wgpu::TextureSampleType::Uint] {
        let mut integer_pair = b.clone();
        integer_pair[0].ty = Some(wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        });
        integer_pair[1].ty = Some(wgpu::BindingType::Sampler(
            wgpu::SamplerBindingType::Filtering,
        ));
        assert!(validate_pairs(&integer_pair, &pairs).is_err());
        integer_pair[1].ty = Some(wgpu::BindingType::Sampler(
            wgpu::SamplerBindingType::NonFiltering,
        ));
        validate_pairs(&integer_pair, &pairs).unwrap();
    }

    r.samplers[0].mag_filter = ComputeFilterMode::Linear;
    assert!(layout::recheck(&b, &pairs, &r, &shapes(&r)).is_err());
    r.samplers[0] = nearest();
    r.textures[0].extent = [2, 1, 1];
    r.textures[0].mips[0] = vec![0; 8];
    layout::recheck(&b, &pairs, &r, &shapes(&r)).unwrap();
    assert_eq!(signature, layout::signature(&b).unwrap());
    r.textures[0].format = ComputeTextureFormat::Rgba8Unorm;
    r.textures[0].mips[0] = vec![0; 8];
    assert!(layout::recheck(&b, &pairs, &r, &shapes(&r)).is_err());
}
#[test]
fn source_texture_mip_payload_and_read_origin_are_not_guessed() {
    let mut r = ComputeDispatchRequest {
        textures: vec![image(1, ComputeTextureFormat::Rgba16Float, [3, 2, 2])],
        ..Default::default()
    };
    r.textures[0].mips[0] = vec![0; 95];
    assert!(ImageShapes::describe(
        &r,
        &wgpu::Limits::default(),
        |f| f.guaranteed_format_features(wgpu::Features::empty()),
        true
    )
    .is_err());
    r.textures[0].mips[0] = vec![0; 96];
    let s = shapes(&r);
    assert_eq!(s.bytes, 96);
    r.texture_readback.push(ComputeTextureReadRange {
        texture_slot: 1,
        mip: 0,
        origin: [u32::MAX, 0, 0],
        extent: [1; 3],
    });
    assert!(reads(&s, &r, 0, &wgpu::Limits::default()).is_err());
}
