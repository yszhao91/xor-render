use super::super::{build_terrain_atlas_files_with_heights, decode, packing};
use super::recipe;
use crate::material_graph::build_terrain_atlas_files;
use image::{DynamicImage, ImageEncoder, Luma, Rgba, RgbaImage};
use std::path::Path;

fn png(path: &Path, width: u32, height: u32, data: &[u8], color: image::ExtendedColorType) {
    let mut file = std::fs::File::create(path).unwrap();
    image::codecs::png::PngEncoder::new(&mut file)
        .write_image(data, width, height, color)
        .unwrap();
}

#[test]
fn real_l16_and_l8_sources_only_replace_alpha_and_keep_v1_files_byte_exact() {
    let temp = tempfile::tempdir().unwrap();
    let pbr = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let p = temp.path().join(format!("pbr{i}_{j}.png"));
            let sample = if j == 1 {
                [128, 128, 255, 77]
            } else {
                [20 + i as u8, 42, 90, 77]
            };
            png(&p, 1, 1, &sample, image::ExtendedColorType::Rgba8);
            p
        })
    });
    let heights = std::array::from_fn(|i| {
        let p = temp.path().join(format!("height{i}.png"));
        let v = [0u16, 32768, 65535][i];
        png(
            &p,
            3,
            5,
            &v.to_ne_bytes().repeat(15),
            image::ExtendedColorType::L16,
        );
        p
    });
    // 原正式文件入口也落实显式低预算；不能只靠BuildPlan私有单元证明。
    for limits in [
        super::super::TerrainMaterialBuildLimits {
            max_decoded_source_bytes: 0,
            ..Default::default()
        },
        super::super::TerrainMaterialBuildLimits {
            max_working_bytes: 0,
            ..Default::default()
        },
        super::super::TerrainMaterialBuildLimits {
            max_source_file_bytes: 0,
            ..Default::default()
        },
    ] {
        assert!(
            build_terrain_atlas_files_with_heights(&recipe(2), &pbr, Some(&heights), limits)
                .is_err()
        );
    }
    assert!(super::super::png_output::encode(RgbaImage::new(1, 1), 1).is_err());
    let old = build_terrain_atlas_files(&recipe(1), &pbr).unwrap();
    let through =
        build_terrain_atlas_files_with_heights(&recipe(1), &pbr, None, Default::default()).unwrap();
    assert_eq!(old.base_color, through.base_color);
    assert_eq!(old.normal, through.normal);
    assert_eq!(old.arm, through.arm);
    let v2 = build_terrain_atlas_files_with_heights(
        &recipe(2),
        &pbr,
        Some(&heights),
        Default::default(),
    )
    .unwrap();
    assert_eq!(old.base_color, v2.base_color);
    assert_eq!(old.normal, v2.normal);
    let a = image::load_from_memory(&old.arm).unwrap().to_rgba8();
    let b = image::load_from_memory(&v2.arm).unwrap().to_rgba8();
    for (p, q) in a.pixels().zip(b.pixels()) {
        assert_eq!(p.0[..3], q.0[..3]);
    }
    for (x, y, expected) in [(0, 0, 0), (127, 0, 128), (0, 127, 255), (127, 127, 255)] {
        assert_eq!(b.get_pixel(x, y)[3], expected);
    }
    let p = temp.path().join("l8.png");
    png(&p, 2, 1, &[64, 64], image::ExtendedColorType::L8);
    let header = decode::probe(&p, 64 << 20).unwrap();
    let image = decode::load(&p, header, 64 << 20).unwrap();
    let mut atlas = RgbaImage::from_pixel(128, 128, Rgba([7, 8, 9, 77]));
    packing::apply_layer(&recipe(2), &mut atlas, 0, image).unwrap();
    assert_eq!(atlas.get_pixel(0, 0).0, [7, 8, 9, 64]);
}

#[test]
fn gray_linear_ramp_wraps_gutter_and_rejects_color_alpha_low_bits_or_missing_source() {
    let gray = image::GrayImage::from_fn(56, 56, |x, _| Luma([x as u8]));
    let mut atlas = RgbaImage::from_pixel(128, 128, Rgba([20, 30, 40, 255]));
    packing::apply_layer(&recipe(2), &mut atlas, 2, DynamicImage::ImageLuma8(gray)).unwrap();
    assert_eq!(atlas.get_pixel(0, 64)[3], 52);
    assert_eq!(atlas.get_pixel(63, 127)[3], 3);
    assert_eq!(atlas.get_pixel(127, 127)[3], 3);
    let temp = tempfile::tempdir().unwrap();
    for (name, data, color) in [
        ("rgb", vec![10, 10, 10], image::ExtendedColorType::Rgb8),
        ("alpha", vec![10, 255], image::ExtendedColorType::La8),
    ] {
        let p = temp.path().join(name);
        png(&p, 1, 1, &data, color);
        assert!(decode::probe(&p, 64 << 20).is_err());
    }
    let p = temp.path().join("gray.png");
    png(&p, 1, 1, &[127], image::ExtendedColorType::L8);
    assert!(decode::probe(&p, 0).is_err());
    let mut bad = std::fs::read(&p).unwrap();
    bad[24] = 4;
    std::fs::write(&p, bad).unwrap();
    assert!(decode::probe(&p, 64 << 20).is_err());
    assert!(decode::probe(&temp.path().join("missing.png"), 64 << 20).is_err());
}

#[test]
fn probed_gray_source_change_is_rejected_before_alpha_write() {
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("height.png");
    png(
        &p,
        3,
        5,
        &127u16.to_ne_bytes().repeat(15),
        image::ExtendedColorType::L16,
    );
    let header = decode::probe(&p, 64 << 20).unwrap();
    png(&p, 3, 5, &[127; 15], image::ExtendedColorType::L8);
    assert!(
        decode::load(&p, header, 64 << 20).is_err(),
        "同尺寸16→8bit不能沿旧准备计划继续"
    );
    png(
        &p,
        5,
        3,
        &127u16.to_ne_bytes().repeat(15),
        image::ExtendedColorType::L16,
    );
    assert!(
        decode::load(&p, header, 64 << 20).is_err(),
        "NPOT尺寸交换不能沿旧准备计划继续"
    );
}
