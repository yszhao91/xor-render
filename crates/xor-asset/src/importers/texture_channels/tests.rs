//! 像素级作者合同：来源 RGB 不变、alpha 非 gamma，错误不发布部分结果。
use super::*;
mod output_boundaries;
fn png(width: u32, pixels: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    image::codecs::png::PngEncoder::new(&mut output)
        .write_image(pixels, width, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    output
}
fn recipe(mode: TextureAlphaComposition) -> TextureChannelRecipe {
    TextureChannelRecipe {
        version: 1,
        alpha_channel: TextureSourceChannel::Red,
        alpha_composition: mode,
    }
}

fn png16(width: u32, samples: Vec<u16>, rgba: bool) -> Vec<u8> {
    let image = if rgba {
        image::DynamicImage::ImageRgba16(image::ImageBuffer::from_raw(width, 1, samples).unwrap())
    } else {
        image::DynamicImage::ImageLuma16(image::ImageBuffer::from_raw(width, 1, samples).unwrap())
    };
    let mut output = Cursor::new(Vec::new());
    image
        .write_to(&mut output, image::ImageFormat::Png)
        .unwrap();
    output.into_inner()
}

#[test]
fn texture_channel_plan_real_16bit_png_normalizes_only_selected_linear_alpha() {
    let values = [0, 128, 129, 32767, 32768, 65535];
    let color = png(6, &[17, 34, 51, 128].repeat(6));
    let alpha = png16(6, values.to_vec(), false);
    let request = recipe(TextureAlphaComposition::Replace);
    let plan = plan_texture_alpha(&color, &alpha, request, Default::default()).unwrap();
    let decoded = image::load_from_memory(&plan.png_bytes)
        .unwrap()
        .into_rgba8();
    for (pixel, expected) in decoded
        .as_chunks::<4>()
        .0
        .iter()
        .zip([0, 0, 1, 127, 128, 255])
    {
        assert_eq!(pixel, &[17, 34, 51, expected]);
    }
    assert_eq!(plan.alpha_sha256, <[u8; 32]>::from(Sha256::digest(&alpha)));
    assert!(plan_texture_alpha(&alpha, &alpha, request, Default::default()).is_err());
    assert!(plan_texture_alpha(
        &color,
        &alpha,
        TextureChannelRecipe {
            alpha_channel: TextureSourceChannel::Alpha,
            ..request
        },
        Default::default()
    )
    .is_err());

    let color = png(1, &[11, 22, 33, 128]);
    let alpha = png16(1, vec![0, 65535, 32768, 16448], true);
    for (channel, expected) in [
        (TextureSourceChannel::Red, 0),
        (TextureSourceChannel::Green, 128),
        (TextureSourceChannel::Blue, 64),
        (TextureSourceChannel::Alpha, 32),
    ] {
        let plan = plan_texture_alpha(
            &color,
            &alpha,
            TextureChannelRecipe {
                alpha_channel: channel,
                ..recipe(TextureAlphaComposition::Multiply)
            },
            Default::default(),
        )
        .unwrap();
        assert_eq!(
            image::load_from_memory(&plan.png_bytes)
                .unwrap()
                .into_rgba8()
                .as_raw(),
            &[11, 22, 33, expected]
        );
    }
}

#[test]
fn texture_channel_plan_16bit_png_accounts_native_decode_and_output_working_capacity() {
    let color = png(1, &[1, 2, 3, 255]);
    let alpha = png16(1, vec![65535], false);
    let request = recipe(TextureAlphaComposition::Replace);
    // 原生 RGBA8 4B + L16 2B + 颜色输出 4B + mask 1B，未隐式展开 RGBA16。
    let limits = TextureChannelLimits {
        max_decoded_bytes: 11,
        ..Default::default()
    };
    let plan = plan_texture_alpha(&color, &alpha, request, limits).unwrap();
    assert!(plan_texture_alpha(
        &color,
        &alpha,
        request,
        TextureChannelLimits {
            max_decoded_bytes: 10,
            ..limits
        }
    )
    .is_err());
    let working = (color.len() + alpha.len() + plan.png_bytes.len()) as u64 + 11 + 4;
    assert!(plan_texture_alpha(
        &color,
        &alpha,
        request,
        TextureChannelLimits {
            max_working_bytes: working,
            ..limits
        }
    )
    .is_ok());
    assert!(plan_texture_alpha(
        &color,
        &alpha,
        request,
        TextureChannelLimits {
            max_working_bytes: working - 1,
            ..limits
        }
    )
    .is_err());
    let rgba16 = png16(1, vec![0, 0, 0, 65535], true);
    assert!(plan_texture_alpha(&color, &rgba16, request, limits).is_err());
    assert!(plan_texture_alpha(
        &color,
        &rgba16,
        request,
        TextureChannelLimits {
            max_decoded_bytes: 17,
            ..limits
        }
    )
    .is_ok());
}

#[test]
fn texture_channel_plan_preserves_srgb_bytes_and_linear_alpha_without_source_changes() {
    let color = png(3, &[16, 32, 48, 128, 64, 128, 192, 128, 2, 4, 8, 128]);
    let alpha = png(3, &[0, 2, 3, 255, 128, 4, 5, 255, 255, 6, 7, 255]);
    let original = color.clone();
    let plan = plan_texture_alpha(
        &color,
        &alpha,
        recipe(TextureAlphaComposition::Replace),
        Default::default(),
    )
    .unwrap();
    assert_eq!(color, original);
    assert_eq!([plan.width, plan.height], [3, 1]);
    let pixels = image::load_from_memory(&plan.png_bytes)
        .unwrap()
        .into_rgba8();
    assert_eq!(
        pixels.as_raw(),
        &[16, 32, 48, 0, 64, 128, 192, 128, 2, 4, 8, 255]
    );
    assert_eq!(plan.color_sha256, <[u8; 32]>::from(Sha256::digest(&color)));
    let plan = plan_texture_alpha(
        &color,
        &alpha,
        recipe(TextureAlphaComposition::Multiply),
        Default::default(),
    )
    .unwrap();
    let pixels = image::load_from_memory(&plan.png_bytes)
        .unwrap()
        .into_rgba8();
    assert_eq!(pixels.as_raw()[3], 0);
    assert_eq!(pixels.as_raw()[7], 64);
    assert_eq!(pixels.as_raw()[11], 128);
}

#[test]
fn texture_channel_plan_rejects_shape_missing_alpha_zero_and_wire_overflow() {
    let color = png(2, &[1, 2, 3, 4, 5, 6, 7, 8]);
    let wrong = png(1, &[1, 2, 3, 4]);
    let request = recipe(TextureAlphaComposition::Replace);
    assert!(plan_texture_alpha(&color, &wrong, request, Default::default()).is_err());
    for limits in [
        TextureChannelLimits {
            max_source_bytes: 0,
            ..Default::default()
        },
        TextureChannelLimits {
            max_decoded_bytes: 0,
            ..Default::default()
        },
        TextureChannelLimits {
            max_working_bytes: 0,
            ..Default::default()
        },
        TextureChannelLimits {
            max_output_bytes: 1,
            ..Default::default()
        },
    ] {
        assert!(plan_texture_alpha(&color, &color, request, limits).is_err());
    }
    let mut rgb = Vec::new();
    image::codecs::png::PngEncoder::new(&mut rgb)
        .write_image(&[1, 2, 3, 4, 5, 6], 2, 1, image::ExtendedColorType::Rgb8)
        .unwrap();
    let request = TextureChannelRecipe {
        alpha_channel: TextureSourceChannel::Alpha,
        ..request
    };
    assert!(plan_texture_alpha(&color, &rgb, request, Default::default()).is_err());
}
