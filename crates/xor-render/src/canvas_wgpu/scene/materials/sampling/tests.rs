//! 独立手算affine/Grad/ABI合同；图像和实际TBN交给本批真实GPU。
use super::*;

#[test]
fn read_plan_tracks_real_slots_affine_sampler_and_residency() {
    let plan = |t: &RenderMaterialTextures| {
        let key = SamplingKey::resolve(t, None, None);
        let bits = key.parameters().scales[2][3];
        assert!(bits == 0 || f32::from_bits(bits).is_normal());
        assert_eq!(key.with_normal_statistics_flags(1).signature()[11], bits);
        bits >> 24
    };
    let mut t = RenderMaterialTextures::default();
    assert_eq!(plan(&t), 0);
    t.metallic_roughness = Some("orm".into());
    assert_eq!(plan(&t), 1);
    t.occlusion = Some("other".into());
    assert_eq!(plan(&t), 3);
    t.occlusion.clone_from(&t.metallic_roughness);
    assert_eq!(plan(&t), 7);
    t.samplers.occlusion =
        Some(xor_asset::TextureSamplerDescriptor::from_codes([1, 0, 1, 5]).unwrap());
    assert_eq!(plan(&t), 3);
    t.samplers.occlusion = None;
    t.coordinates.occlusion = Some(xor_asset::TextureUvTransform {
        tex_coord: 1,
        ..Default::default()
    });
    assert_eq!(plan(&t), 3);
    t.coordinates.occlusion = None;
    t.emissive = Some("glow".into());
    assert_eq!(plan(&t), 15);
    let mut scales = [[1.0; 2]; 5];
    scales[2][0] = 1.5;
    let key = SamplingKey::from_slots(scales).with_texture_reads(&t);
    assert_eq!(key.signature()[11] >> 24, 11);
    let mut mips = [[1, 1, 1, 0]; 5];
    mips[3] = [2, 2, 2, 1];
    let key = SamplingKey::from_slots([[1.0; 2]; 5])
        .with_source_mips(mips)
        .with_texture_reads(&t);
    assert_eq!(key.signature()[11] >> 24, 11);
}
#[test]
fn five_slot_uniform_has_exact_288_byte_layout_and_independent_affine_bits() {
    assert_eq!(std::mem::size_of::<MaterialSampling>(), 288);
    let mut textures = RenderMaterialTextures::default();
    textures.coordinates.normal = Some(xor_asset::TextureUvTransform {
        tex_coord: 1,
        offset: [0.25, -0.5],
        rotation: 0.0,
        scale: [-2.0, 3.0],
    });
    let words = SamplingKey::resolve(&textures, None, None).signature();
    assert_eq!(
        words[..12],
        [
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            1.0f32.to_bits(),
            0,
            0
        ]
    );
    assert_eq!(
        words[20..28],
        [
            (-2.0f32).to_bits(),
            0,
            0.25f32.to_bits(),
            1,
            0,
            3.0f32.to_bits(),
            (-0.5f32).to_bits(),
            1
        ]
    );
    let identity = SamplingKey::from_slots([[1.0; 2]; 5]);
    assert_eq!(identity.signature()[27], 0);
    assert_eq!(identity.with_derivative_normal(true).signature()[27], 1);
    assert_eq!(bytemuck::bytes_of(&identity.parameters()).len(), 288);
    // 同resolved默认（含显式reset）必须同采样；几何切线来源不同才另立framekey。
    let mut reset = RenderMaterialTextures::default();
    reset.coordinates.normal = Some(Default::default());
    assert_eq!(identity, SamplingKey::resolve(&reset, None, None));
    assert_ne!(identity, SamplingKey::from_slots([[0.5; 2]; 5]));
}

#[test]
fn source_mips_are_integer_tail_identity_and_never_reconstructed_from_npot_scales() {
    use crate::canvas_wgpu::scene::textures::TextureSamplingMetadata;
    let metadata = std::collections::HashMap::from([(
        "npot".to_owned(),
        TextureSamplingMetadata {
            scale: [7.0 / 6.0, 1.5],
            source_mips: [7, 3, 3, 1],
        },
    )]);
    let textures = RenderMaterialTextures {
        base_color: Some("npot".into()),
        normal: Some("unpublished".into()),
        ..Default::default()
    };
    let empty = std::collections::HashMap::new();
    let flags = std::collections::HashMap::new();
    let quality = super::super::TextureQualityView {
        textures: &[],
        sampling_metadata: &metadata,
        mip_provenances: &empty,
        normal_statistics_flags: &flags,
    };
    let key = SamplingKey::resolve(&textures, Some(quality), None);
    let p = key.parameters();
    assert_eq!(
        p.source_mips,
        [
            [7, 3, 3, 1],
            [8, 8, 1, 0],
            [1, 1, 1, 0],
            [1, 1, 1, 0],
            [1, 1, 1, 0]
        ]
    );
    assert_eq!(std::mem::offset_of!(MaterialSampling, source_mips), 208);
    let changed = std::collections::HashMap::from([(
        "npot".to_owned(),
        TextureSamplingMetadata {
            scale: [7.0 / 6.0, 1.5],
            source_mips: [14, 6, 4, 2],
        },
    )]);
    assert_ne!(
        key,
        SamplingKey::resolve(
            &textures,
            Some(super::super::TextureQualityView {
                sampling_metadata: &changed,
                ..quality
            }),
            None
        ),
        "相同梯度尺度不是相同源mip域，必须COW新的采样Owner"
    );
}
