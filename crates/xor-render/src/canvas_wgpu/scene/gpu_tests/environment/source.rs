//! A组常量/黑输出，正式 RGBE 高动态幅值与实际原始源半量化。
use super::*;

#[test]
#[ignore = "真实GPU：HDR正规Importer/half源上传/实际CS幅值，不走RGBA8"]
fn formal_hdr_values_reach_real_panorama_and_cooked_cube() {
    let (device, queue) = device(false);
    let asset = fixtures::hdr_file();
    let (_, outputs, _) = support::prepared(&device, &queue, &asset, "e36-formal-hdr-production");
    let source = capture::read(
        outputs.panorama.as_ref().unwrap(),
        0,
        0,
        &device,
        &queue,
        "e36-formal-hdr-panorama",
    );
    assert_eq!(
        (source.width, source.height),
        (asset.width(), asset.height())
    );
    let mut amplitudes = [false; 4];
    for (actual, raw) in source.pixels.iter().zip(asset.rgba32f()) {
        for i in 0..3 {
            let expected = f64::from(raw[i]);
            assert!((actual[i] - expected).abs() <= capture::half_ulp(expected) * 0.5);
            for (found, reference) in amplitudes.iter_mut().zip([0.25, 2.0, 10.0, 1024.0]) {
                *found |= expected == reference;
            }
        }
        assert_eq!(actual[3], 1.0);
    }
    assert_eq!(amplitudes, [true; 4], "正式文件必须包含真实HDR幅值");
    let raw = oracle::Panorama::from_float(asset.width(), asset.height(), asset.rgba32f());
    let cube = capture::cube(
        outputs.source_cube.as_ref().unwrap(),
        0,
        &device,
        &queue,
        "e36-formal-hdr-source",
    );
    gates::assert_energy("formal RGBE", cube.energy(), raw.pixel_energy());
    assert!(
        cube.faces
            .iter()
            .flat_map(|f| &f.pixels)
            .any(|p| p[0] > 10.0),
        "卷积源不能夹到0..1"
    );
}

#[test]
#[ignore = "真实GPU：全部Cube空间/粗糙mip与diffuse常量和黑保真"]
fn constant_and_black_cubes_preserve_all_mips_and_diffuse() {
    let (device, queue) = device(false);
    for (case, color) in [[0.0; 3], [0.25, 2.0, 1024.0]].into_iter().enumerate() {
        let asset = fixtures::analytic(1024, fixtures::Field::Constant(color), case as u64 + 1);
        let (_, outputs, actual) = support::prepared(
            &device,
            &queue,
            &asset,
            &format!("e36-constant{case}-production"),
        );
        for (kind, binding, count) in [
            (
                "source",
                outputs.source_cube.as_ref().unwrap(),
                outputs.source_mip_count,
            ),
            ("prefilter", &outputs.prefilter, outputs.prefilter_mip_count),
            ("diffuse", &outputs.diffuse, 1),
        ] {
            for mip in 0..count {
                let cube = capture::cube(
                    binding,
                    mip,
                    &device,
                    &queue,
                    &format!("e36-constant{case}-{kind}"),
                );
                for pixel in cube.faces.iter().flat_map(|face| &face.pixels) {
                    for i in 0..3 {
                        let tolerance = if color[i] == 0.0 {
                            gates::ZERO_ABSOLUTE
                        } else {
                            color[i] * gates::CONSTANT_RELATIVE + 2.0 * capture::half_ulp(color[i])
                        };
                        assert!(
                            (pixel[i] - color[i]).abs() <= tolerance,
                            "{kind} mip{mip} axis{i} {} != {}",
                            pixel[i],
                            color[i]
                        );
                    }
                }
            }
        }
        if case == 0 {
            assert_eq!(support::center(&actual), [0.0; 3]);
        }
    }
}
