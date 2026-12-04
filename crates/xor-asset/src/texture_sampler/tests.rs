//! 有限身份、实例显式重置与当前作者合同，不做GPU性能推断。
use super::*;
#[test]
fn sampler_domain_identity_inheritance_reset_and_strict_material_schema() {
    let mut seen = [false; TextureSamplerDescriptor::COMBINATION_COUNT];
    for s in 0..3 {
        for t in 0..3 {
            for mag in 0..2 {
                for min in 0..6 {
                    let d = TextureSamplerDescriptor::from_codes([s, t, mag, min]).unwrap();
                    assert!(!seen[d.cache_index()]);
                    seen[d.cache_index()] = true;
                    assert_eq!(d.codes(), [s, t, mag, min]);
                    assert_eq!(d.uses_mipmaps(), min >= 2);
                }
            }
        }
    }
    assert!(seen.into_iter().all(|v| v));
    for codes in [[3, 0, 0, 0], [0, 3, 0, 0], [0, 0, 2, 0], [0, 0, 0, 6]] {
        assert!(TextureSamplerDescriptor::from_codes(codes).is_err());
    }
    let custom = TextureSamplerDescriptor::from_codes([1, 2, 0, 2]).unwrap();
    let mut parent = MaterialTextureSamplers::from_slots([Some(custom); 5]);
    parent.apply_overrides(MaterialTextureSamplers::default());
    assert_eq!(parent.resolved(), [custom; 5]);
    parent.apply_overrides(MaterialTextureSamplers {
        normal: Some(Default::default()),
        ..Default::default()
    });
    assert_eq!(parent.normal, Some(TextureSamplerDescriptor::default()));
    assert_eq!(parent.base_color, Some(custom));
    assert!(crate::MaterialPayload::from_toml_str("name='旧材质'").is_err());
    let current =
        crate::MaterialPayload::from_toml_str("schema='xor-material/12'\nname='材质'").unwrap();
    let text = toml::to_string(&current).unwrap();
    assert!(!text.contains("samplers"));
    let source = "schema='xor-material/12'\nname='采样材质'\n[textures.samplers.normal]\nwrap_s='clamp_to_edge'\nmin_filter='nearest'";
    let typed = crate::MaterialPayload::from_toml_str(source).unwrap();
    assert_eq!(
        typed.textures.samplers.normal.unwrap().min_filter,
        TextureMinFilter::Nearest
    );
    let old_source = source.replacen("xor-material/12", "xor-material/1", 1);
    assert_ne!(old_source, source, "旧版本负控必须真实改变schema");
    assert!(crate::MaterialPayload::from_toml_str(&old_source).is_err());
    assert!(crate::MaterialPayload::from_toml_str(&source.replace("nearest", "invalid")).is_err());
    assert!(crate::MaterialPayload::from_toml_str(&format!("{source}\nunknown=1")).is_err());
}
