use super::*;

#[test]
fn generation_is_seeded_row_major_r8_and_uses_center_for_single_pixel_axes() {
    let options = PerlinNoiseTextureOptions {
        width: 17,
        height: 11,
        ..Default::default()
    };
    let first = generate_perlin_noise_texture(options, NoiseTextureLimits::default()).unwrap();
    let second = generate_perlin_noise_texture(options, NoiseTextureLimits::default()).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.pixels.len(), 17 * 11);
    assert!(first.pixels.iter().any(|value| *value != first.pixels[0]));
    let changed_seed = generate_perlin_noise_texture(
        PerlinNoiseTextureOptions {
            seed: options.seed + 1,
            ..options
        },
        NoiseTextureLimits::default(),
    )
    .unwrap();
    assert_ne!(first.pixels, changed_seed.pixels);

    let single = PerlinNoiseTextureOptions {
        width: 1,
        height: 1,
        ..options
    };
    let pixel = generate_perlin_noise_texture(single, NoiseTextureLimits::default()).unwrap();
    let reference = rcmg_game::procgen::PerlinNoise::new(single.seed).fbm2d(
        0.5 * single.frequency,
        0.5 * single.frequency,
        single.octaves,
        single.lacunarity,
        single.persistence,
    );
    assert_eq!(
        pixel.pixels,
        [((0.5 + 0.5 * reference) * 255.0).round() as u8]
    );
}

#[test]
fn rejects_invalid_fbm_parameters_and_sample_budget_before_allocation() {
    let limits = NoiseTextureLimits {
        max_samples: 12,
        ..Default::default()
    };
    let too_large = PerlinNoiseTextureOptions {
        width: 4,
        height: 4,
        ..Default::default()
    };
    assert!(matches!(
        generate_perlin_noise_texture(too_large, limits),
        Err(NoiseTextureError::SampleBudget {
            requested: 16,
            maximum: 12
        })
    ));
    let invalid = PerlinNoiseTextureOptions {
        octaves: 0,
        ..Default::default()
    };
    assert_eq!(
        generate_perlin_noise_texture(invalid, NoiseTextureLimits::default()),
        Err(NoiseTextureError::InvalidOptions)
    );
    let excessive = PerlinNoiseTextureOptions {
        frequency: 128.0,
        octaves: 8,
        lacunarity: 4.0,
        ..Default::default()
    };
    assert_eq!(
        generate_perlin_noise_texture(excessive, NoiseTextureLimits::default()),
        Err(NoiseTextureError::InvalidOptions)
    );
}
