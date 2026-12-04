//! 真glTF同图多阈值/因子/普通颜色用途与原wire证明，不按植被文件名特判。
use super::super::*;
use super::static_fixture::Fixture;
use serde_json::json;

fn coverage(cutoff: f32, factor: f32) -> crate::TextureMipRecipe {
    crate::TextureMipRecipe::Color {
        alpha: crate::TextureAlphaFilter::cutoff_coverage(cutoff, factor).unwrap(),
    }
}

#[test]
fn actual_mask_base_colors_keep_cutoff_factor_variants_and_independent_other_slots() {
    let mut f = Fixture::new();
    let declarations = [
        ("MASK", 0.5, 1.0),
        ("MASK", 0.6, 1.0),
        ("MASK", 0.5, 0.5),
        ("OPAQUE", 0.5, 1.0),
        ("BLEND", 0.5, 1.0),
    ];
    f.json["materials"] = serde_json::Value::Array(
        declarations
            .iter()
            .map(|(mode, cutoff, factor)| {
                json!({
        "alphaMode":mode,"alphaCutoff":cutoff,"pbrMetallicRoughness":{
            "baseColorTexture":{"index":0},"baseColorFactor":[1.0,1.0,1.0,factor]},
        "emissiveTexture":{"index":0}})
            })
            .collect(),
    );
    let primitive = f.json["meshes"][0]["primitives"][0].clone();
    f.json["meshes"][0]["primitives"] = serde_json::Value::Array(
        (0..5)
            .map(|index| {
                let mut p = primitive.clone();
                p["material"] = json!(index);
                p
            })
            .collect(),
    );
    let output = f.import(Default::default()).unwrap();
    assert_eq!(&output.data[8..10], &12u16.to_le_bytes());
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    assert_eq!(
        model.images.len(),
        4,
        "同一图片有三种真实MASK用途与一个普通颜色用途"
    );
    let independent = crate::TextureMipRecipe::Color {
        alpha: crate::TextureAlphaFilter::Independent,
    };
    for (index, m) in model.materials.iter().enumerate() {
        assert_eq!(
            m.base_color_texture.unwrap().recipe,
            if index < 3 {
                coverage(declarations[index].1, declarations[index].2)
            } else {
                independent
            }
        );
        assert_eq!(m.emissive_texture.unwrap().recipe, independent);
        let base = m.base_color_texture.unwrap();
        let key = base.asset_key("asset:123456789abcdef0").unwrap();
        assert_eq!(
            ModelTextureReference::from_suffix(key.split_once('#').unwrap().1).unwrap(),
            base
        );
        assert_eq!(m.alpha_cutoff, declarations[index].1);
        assert_eq!(m.base_color_factor[3], declarations[index].2);
    }
    assert_ne!(
        model.materials[0].base_color_texture,
        model.materials[1].base_color_texture
    );
    assert_ne!(
        model.materials[0].base_color_texture,
        model.materials[2].base_color_texture
    );
    for image in &model.images {
        let p = image.texture.mip_provenance.unwrap();
        assert_eq!(p.recipe(), image.recipe);
        let bank = image.texture.encode().unwrap();
        assert_eq!(
            super::super::payload::texture_bytes(&image.texture).unwrap(),
            bank.len() as u64,
            "模型目录必须精确计算参数化纹理wire，不能以padding掩盖计数缺失"
        );
        assert_eq!(
            crate::TexturePayload::encoded_mip_provenance(&bank).unwrap(),
            Some(p)
        );
    }
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        output.data
    );
    for version in [2u16, 11] {
        let mut fake = output.data.clone();
        fake[8..10].copy_from_slice(&version.to_le_bytes());
        assert!(validate_encoded_model_payload(&fake, Default::default()).is_err());
    }
    let mut tampered = model.clone();
    tampered.materials[0].alpha_cutoff = 0.75;
    assert!(encode_model_payload(&tampered, Default::default()).is_err());
    let mut tampered = model.clone();
    tampered.materials[0].emissive_texture = tampered.materials[0].base_color_texture;
    assert!(encode_model_payload(&tampered, Default::default()).is_err());
}

#[test]
fn zero_factor_and_impossible_mask_thresholds_remain_valid_source_semantics() {
    for (cutoff, factor) in [(0.0, 0.0), (0.5, 0.0), (1.25, 1.0)] {
        let mut f = Fixture::new();
        f.json["materials"][1]["alphaCutoff"] = json!(cutoff);
        f.json["materials"][1]["pbrMetallicRoughness"]["baseColorFactor"] =
            json!([1.0, 1.0, 1.0, factor]);
        let output = f.import(Default::default()).unwrap();
        let model = decode_model_payload(&output.data, Default::default()).unwrap();
        assert_eq!(
            model.materials[0].base_color_texture.unwrap().recipe,
            coverage(cutoff, factor)
        );
        assert_eq!(model.materials[0].base_color_factor[3], factor);
        assert_eq!(model.materials[0].alpha_cutoff, cutoff);
    }
}

#[test]
fn opaque_import_preserves_original_color_banks_and_can_decode_legacy_mask_wire() {
    let f = Fixture::opaque();
    let output = f.import(Default::default()).unwrap();
    assert_eq!(&output.data[8..10], &2u16.to_le_bytes());
    let mut model = decode_model_payload(&output.data, Default::default()).unwrap();
    assert_eq!(model.images.len(), 3);
    // 旧MASK Independent是已存来源，不因新生产者选择覆盖配方而禁止旧字节解码。
    model.materials[0].alpha_mode = crate::MaterialAlphaMode::Mask;
    let old = encode_model_payload(&model, Default::default()).unwrap();
    assert_eq!(&old[8..10], &2u16.to_le_bytes());
    assert_eq!(
        decode_model_payload(&old, Default::default()).unwrap(),
        model
    );
    assert_eq!(
        model.materials[0].base_color_texture,
        model.materials[0].emissive_texture
    );
}
