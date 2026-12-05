//! 旧176B前缀保持，ABI7追加atlas与作者零值/旋转/Unlit域合同；不声称Shader GPU消费者已完成。
use super::*;
use crate::production::RenderMaterialTextures;
#[test]
fn e80_surface_abi6_prefix_presence_rotation_and_sparse_size_are_paired() {
    assert_eq!(MaterialParameters::BYTE_SIZE, 224);
    assert_eq!(MaterialParameters::WORDS, 56);
    assert_eq!(std::mem::offset_of!(MaterialParameters, coverage), 192);
    assert_eq!(std::mem::offset_of!(MaterialParameters, transmission), 112);
    assert_eq!(std::mem::offset_of!(MaterialParameters, attenuation), 128);
    assert_eq!(std::mem::offset_of!(MaterialParameters, anisotropy), 144);
    assert_eq!(std::mem::offset_of!(MaterialParameters, sheen), 160);
    let old = RenderMaterialSurface::default();
    let plain = MaterialParameters::from_inline(&old, &Default::default());
    assert_eq!(plain.anisotropy, [0., 1., 0., 0.]);
    assert_eq!(plain.sheen, [0.; 4]);
    for bits in 0..4 {
        let textures = RenderMaterialTextures {
            anisotropy: (bits & 1 != 0).then(Default::default),
            sheen: (bits & 2 != 0).then(Default::default),
            ..Default::default()
        };
        let p = MaterialParameters::from_inline(&old, &textures);
        assert_eq!(p.anisotropy[3], bits as f32);
        assert_eq!(p.signature()[..36], plain.signature()[..36]);
        assert!(p.validate().is_ok());
        let unlit = RenderMaterialSurface {
            unlit: true,
            ..old.clone()
        };
        assert_eq!(
            MaterialParameters::from_inline(&unlit, &textures)
                .validate()
                .is_ok(),
            bits == 0
        );
    }
    let surface = RenderMaterialSurface {
        anisotropy: Some(xor_asset::AnisotropyParameters {
            strength: 0.7,
            rotation: -12.34567,
        }),
        sheen: Some(xor_asset::SheenParameters {
            color: [0.1, 0.3, 0.5],
            roughness: 0.2,
        }),
        ..old
    };
    let p = MaterialParameters::from_inline(&surface, &Default::default());
    let (sin, cos) = (-12.34567_f32).sin_cos();
    assert_eq!(p.anisotropy, [0.7, cos, sin, 3.]);
    assert_eq!(p.sheen, [0.1, 0.3, 0.5, 0.2]);
    assert!(p.validate().is_ok());
    for invalid in [f32::NAN, -0.1, 1.1] {
        let mut bad = p;
        bad.sheen[3] = invalid;
        assert!(bad.validate().is_err());
    }
}
