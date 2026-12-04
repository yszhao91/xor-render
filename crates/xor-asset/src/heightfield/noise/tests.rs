use super::*;

#[test]
fn cancellable_generation_keeps_v1_v2_bits_and_aborts_at_real_row_boundary() {
    let base = HeightfieldNoiseRecipe {
        resolution: [17, 9],
        ..Default::default()
    };
    for recipe in [
        base.clone(),
        HeightfieldNoiseRecipe {
            version: 2,
            landforms: Some(Default::default()),
            ..base
        },
    ] {
        assert_eq!(
            recipe.generate().unwrap(),
            recipe.generate_cancellable(&|| false, |_, _| {}).unwrap()
        );
        let rows = std::cell::Cell::new(0);
        assert!(recipe
            .generate_cancellable(&|| rows.get() == 2, |row, _| rows.set(row))
            .is_err());
        assert_eq!(rows.get(), 2);
    }
}
use crate::{decode_heightfield_payload, encode_heightfield_payload};

#[test]
fn version_one_keeps_fixed_golden_height_bits() {
    // 独立整数哈希与中点插值计算的固定样本，防止算法改动悄然复用版本 1。
    let source = HeightfieldNoiseRecipe {
        resolution: [3, 3],
        seed: 1,
        frequency: 1.0,
        octaves: 1,
        min_height: 0.0,
        max_height: 1.0,
        ..Default::default()
    }
    .generate()
    .unwrap();
    assert_eq!(
        source
            .heights()
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>(),
        [
            0x3ed1_1322,
            0x3f18_da1a,
            0x3f49_2aa3,
            0x3f1c_1e20,
            0x3f30_b3d5,
            0x3f45_498b,
            0x3f4f_b2af,
            0x3f48_8d91,
            0x3f41_6872,
        ]
    );
}

#[test]
fn recipe_reproduces_seed_and_preserves_codec_identity() {
    let recipe = HeightfieldNoiseRecipe::default();
    let source = recipe.generate().unwrap();
    assert_eq!(source, recipe.generate().unwrap());
    assert_eq!((source.width(), source.height()), (129, 129));
    assert!(source
        .heights()
        .iter()
        .all(|height| (-0.2..=0.6).contains(height)));
    let variation = source
        .heights()
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .count();
    assert!(variation > 16_000, "高度图必须含实际变化而不是常量占位");
    let alternate = HeightfieldNoiseRecipe {
        seed: 812,
        ..recipe
    }
    .generate()
    .unwrap();
    assert_ne!(source.source_digest(), alternate.source_digest());
    let bytes = encode_heightfield_payload(&source, Default::default()).unwrap();
    let restored = decode_heightfield_payload(&bytes, Default::default()).unwrap();
    assert_eq!(source, restored);
}

#[test]
fn normalized_coordinates_are_independent_of_output_resolution() {
    let recipe = HeightfieldNoiseRecipe {
        resolution: [9, 5],
        seed: u32::MAX,
        frequency: 1.75,
        octaves: 8,
        min_height: -9.0,
        max_height: 3.0,
        ..Default::default()
    };
    let coarse = recipe.generate().unwrap();
    let fine = HeightfieldNoiseRecipe {
        resolution: [17, 9],
        ..recipe
    }
    .generate()
    .unwrap();
    for z in 0..5 {
        for x in 0..9 {
            assert_eq!(
                coarse.heights()[z * 9 + x].to_bits(),
                fine.heights()[(z * 2) * 17 + x * 2].to_bits()
            );
        }
    }
}

#[test]
fn constant_signed_height_and_extreme_valid_parameters_remain_finite() {
    let source = HeightfieldNoiseRecipe {
        resolution: [3, 5],
        min_height: -12.5,
        max_height: -12.5,
        frequency: 128.0,
        octaves: 8,
        ..Default::default()
    }
    .generate()
    .unwrap();
    assert!(source.heights().iter().all(|value| *value == -12.5));
    for frequency in [0.001, 128.0] {
        let source = HeightfieldNoiseRecipe {
            resolution: [3, 3],
            frequency,
            min_height: -1_000_000.0,
            max_height: 1_000_000.0,
            octaves: 8,
            ..Default::default()
        }
        .generate()
        .unwrap();
        assert!(source
            .heights()
            .iter()
            .all(|value| value.is_finite() && (-1_000_000.0..=1_000_000.0).contains(value)));
    }
}

#[test]
fn malformed_recipes_are_rejected_before_generation() {
    let base = HeightfieldNoiseRecipe::default();
    let mut cases = vec![
        HeightfieldNoiseRecipe {
            version: 0,
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            resolution: [2, 129],
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            resolution: [129, 2050],
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            octaves: 0,
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            octaves: 9,
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            min_height: 1.0,
            max_height: -1.0,
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            min_height: -1_000_001.0,
            ..base.clone()
        },
        HeightfieldNoiseRecipe {
            max_height: 1_000_001.0,
            ..base.clone()
        },
    ];
    for frequency in [0.0, 0.0009, 128.01, f32::NAN, f32::INFINITY] {
        cases.push(HeightfieldNoiseRecipe {
            frequency,
            ..base.clone()
        });
    }
    for non_finite in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
        cases.push(HeightfieldNoiseRecipe {
            min_height: non_finite,
            ..base.clone()
        });
        cases.push(HeightfieldNoiseRecipe {
            max_height: non_finite,
            ..base.clone()
        });
    }
    for recipe in cases {
        assert!(recipe.validate().is_err());
        assert!(recipe.generate().is_err());
    }
    assert!(HeightfieldNoiseRecipe {
        resolution: [2049, 2049],
        ..base
    }
    .validate()
    .is_ok());
}

#[test]
fn serialized_recipe_is_explicit_and_rejects_unknown_fields() {
    let original = HeightfieldNoiseRecipe::default();
    let mut value = serde_json::to_value(&original).unwrap();
    assert_eq!(
        serde_json::from_value::<HeightfieldNoiseRecipe>(value.clone()).unwrap(),
        original
    );
    value["private_seed_override"] = serde_json::json!(42);
    assert!(serde_json::from_value::<HeightfieldNoiseRecipe>(value).is_err());
    assert!(serde_json::from_str::<HeightfieldNoiseRecipe>("{}").is_err());
}
