use super::*;
use crate::{decode_heightfield_payload, encode_heightfield_payload};

fn recipe() -> HeightfieldNoiseRecipe {
    HeightfieldNoiseRecipe {
        version: 2,
        resolution: [33, 17],
        landforms: Some(HeightfieldLandforms::default()),
        ..Default::default()
    }
}

#[test]
fn landforms_preserve_source_codec_and_resolution_independent_samples() {
    let recipe = recipe();
    let coarse = recipe.generate().unwrap();
    let fine = HeightfieldNoiseRecipe {
        resolution: [65, 33],
        ..recipe.clone()
    }
    .generate()
    .unwrap();
    for z in 0..17 {
        for x in 0..33 {
            assert_eq!(
                coarse.heights()[z * 33 + x].to_bits(),
                fine.heights()[(z * 2) * 65 + x * 2].to_bits()
            );
        }
    }
    let wire = encode_heightfield_payload(&coarse, Default::default()).unwrap();
    assert_eq!(
        decode_heightfield_payload(&wire, Default::default()).unwrap(),
        coarse
    );
    let serialized = serde_json::to_vec(&recipe).unwrap();
    let restored: HeightfieldNoiseRecipe = serde_json::from_slice(&serialized).unwrap();
    assert_eq!(restored.generate().unwrap(), coarse);
    let alternate = HeightfieldNoiseRecipe { seed: 77, ..recipe }
        .generate()
        .unwrap();
    assert_ne!(coarse.source_digest(), alternate.source_digest());
}

#[test]
fn valley_carves_original_height_without_raising_lowlands_or_changing_outer_samples() {
    let mut recipe = recipe();
    let original = recipe.generate().unwrap();
    recipe.landforms.as_mut().unwrap().valley = Some(HeightfieldValley {
        center_x: 0.5,
        half_width: 0.1,
        meander_amplitude: 0.0,
        meander_cycles: 2.0,
        floor_fraction: 0.05,
        strength: 1.0,
    });
    let carved = recipe.generate().unwrap();
    let floor = (f64::from(recipe.min_height)
        + (f64::from(recipe.max_height) - f64::from(recipe.min_height)) * 0.05_f32 as f64)
        as f32;
    for z in 0..17 {
        for x in 0..33 {
            let offset = z * 33 + x;
            assert!(carved.heights()[offset] <= original.heights()[offset]);
            if x == 0 || x == 32 {
                assert_eq!(
                    carved.heights()[offset].to_bits(),
                    original.heights()[offset].to_bits()
                );
            }
        }
        assert_eq!(
            carved.heights()[z * 33 + 16],
            original.heights()[z * 33 + 16].min(floor)
        );
    }
}

#[test]
fn version_contract_and_nonfinite_landforms_reject_before_source_allocation() {
    let mut recipe = recipe();
    recipe.version = 1;
    assert!(recipe.generate().is_err());
    recipe.version = 2;
    recipe.landforms = None;
    assert!(recipe.generate().is_err());
    for value in [f32::NAN, f32::INFINITY, -0.01, 0.251] {
        let mut invalid = self::recipe();
        invalid.landforms.as_mut().unwrap().warp_amplitude = value;
        assert!(invalid.generate().is_err());
    }
    let mut extreme = self::recipe();
    let landforms = extreme.landforms.as_mut().unwrap();
    landforms.warp_amplitude = 0.25;
    landforms.warp_frequency = 32.0;
    landforms.ridge_sharpness = 8.0;
    assert!(extreme
        .generate()
        .unwrap()
        .heights()
        .iter()
        .all(|h| h.is_finite()));
}

#[test]
fn signed_domain_warp_samples_remain_continuous_across_origin() {
    let below = value_noise(42, -1.0e-6, 0.3);
    let above = value_noise(42, 1.0e-6, 0.3);
    assert!((below - above).abs() < 1.0e-10);
    assert!((0.0..=1.0).contains(&below));
}
