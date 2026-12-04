//! 同文件有界探测、严格读回和真实小HDR一致性；不把探测当原子文件快照。
use super::*;
use std::{fs, io::Seek};

fn probe(path: &std::path::Path) -> EnvironmentImportProbe {
    EnvironmentImporter::probe(path, &Default::default(), &Default::default()).unwrap()
}
fn load(probe: EnvironmentImportProbe) -> Result<EnvironmentPayload, EnvironmentImportError> {
    EnvironmentImporter::load_probed_payload(probe, &Default::default(), &Default::default())
}

#[test]
fn real_eight_by_four_probe_matches_sync_all_float_bits_and_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.HDR");
    fs::write(&path, HDR).unwrap();
    let mut inspected = probe(&path);
    assert_eq!((inspected.width(), inspected.height()), (8, 4));
    assert_eq!(inspected.file_bytes(), HDR.len() as u64);
    assert_eq!(inspected.header_allowance_bytes(), 2_109_440);
    assert_eq!(
        inspected.file.stream_position().unwrap(),
        inspected.header.raw_bytes as u64
    );
    assert!(inspected.header.raw_bytes < HDR.len());
    let actual = load(inspected).unwrap();
    let sync =
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()).unwrap();
    assert_eq!(actual.metadata(), sync.metadata());
    for (actual, expected) in actual.rgba32f().iter().zip(sync.rgba32f()) {
        assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
    }
    assert_eq!(actual.rgba32f().len(), 32);
    assert_eq!(actual.rgba32f()[6], [1024.0, 1024.0, 1024.0, 1.0]);
    assert_eq!(
        actual.metadata().exposure_product().to_bits(),
        3.0_f64.to_bits()
    );
    assert_eq!(actual.metadata().exposure_encoded(), ["0.5", "6"]);
}

#[test]
fn non_power_of_two_crlf_panorama_matches_sync_without_resize_or_exposure_scale() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("npot.hdr");
    let mut source = b"#?RADIANCE\r\nFORMAT=32-bit_rle_rgbe\r\nPRIMARIES=0.64 0.33 0.30 0.60 0.15 0.06 0.3127 0.3290\r\nEXPOSURE=.5\r\n\r\n-Y 3 +X 6\r\n".to_vec();
    source.extend([128, 64, 32, 130].repeat(18));
    fs::write(&path, source).unwrap();
    let inspected = probe(&path);
    assert_eq!((inspected.width(), inspected.height()), (6, 3));
    let actual = load(inspected).unwrap();
    let sync =
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()).unwrap();
    assert_eq!(actual, sync);
    assert_eq!(actual.rgba32f(), [[2.0, 1.0, 0.5, 1.0]; 18]);
    assert_eq!(actual.metadata().exposure_encoded(), [".5"]);
    assert_eq!(
        actual.metadata().colorimetry(),
        EnvironmentColorimetry::DeclaredLinearRec709D65
    );
}

#[test]
fn probe_reads_only_bounded_header_even_when_pixel_body_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("header-only.hdr");
    let header = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n";
    fs::write(&path, header).unwrap();
    let context = EnvironmentImportContext {
        max_cpu_peak_bytes: 2_109_440,
        ..Default::default()
    };
    let inspected = EnvironmentImporter::probe(&path, &Default::default(), &context).unwrap();
    assert_eq!((inspected.width(), inspected.height()), (2, 1));
    assert_eq!(inspected.file_bytes(), header.len() as u64);
    assert!(matches!(
        load(inspected),
        Err(EnvironmentImportError::Decode(_))
    ));
}

#[test]
fn source_growth_and_truncation_are_rejected_on_same_file_before_decode() {
    for growth in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("changed.hdr");
        fs::write(&path, HDR).unwrap();
        let inspected = probe(&path);
        let len = if growth { HDR.len() + 1 } else { HDR.len() - 1 };
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(len as u64)
            .unwrap();
        assert!(matches!(
            load(inspected),
            Err(EnvironmentImportError::Io(_))
        ));
    }
}

#[test]
fn same_length_metadata_dimensions_and_canonical_comment_changes_reject() {
    let original = bytes("# probe-a\nEXPOSURE=0.5\n", 2, 1, [128, 128, 128, 127]);
    // 尺寸变化也保持合法2:1，确认在解码像素前拒绝探测头与读回头不一致。
    for (from, to) in [
        ("probe-a", "probe-b"),
        ("0.5", "0.6"),
        ("-Y 1 +X 2", "-Y 2 +X 4"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("header-changed.hdr");
        fs::write(&path, &original).unwrap();
        let inspected = probe(&path);
        let offset = original
            .windows(from.len())
            .position(|v| v == from.as_bytes())
            .unwrap();
        let mut changed = original.clone();
        changed[offset..offset + from.len()].copy_from_slice(to.as_bytes());
        assert_eq!(changed.len(), original.len());
        fs::write(&path, changed).unwrap();
        let actual = load(inspected);
        assert!(
            matches!(
                actual,
                Err(EnvironmentImportError::InvalidHeader(
                    "HDR文件探测头与读回头不一致"
                ))
            ),
            "头变化{from:?}→{to:?}的实际结果为{actual:?}"
        );
    }
}

#[test]
fn changed_header_with_illegal_aspect_preserves_dimension_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("aspect-changed.hdr");
    let original = bytes("", 2, 1, [128, 128, 128, 127]);
    fs::write(&path, &original).unwrap();
    let inspected = probe(&path);
    let offset = original.windows(4).position(|v| v == b"-Y 1").unwrap();
    let mut changed = original.clone();
    changed[offset..offset + 4].copy_from_slice(b"-Y 2");
    assert_eq!(changed.len(), original.len());
    fs::write(&path, changed).unwrap();
    // 读回头先受原尺寸合同约束，非法2:2不能被探测头比较误当合法来源。
    let actual = load(inspected);
    assert!(
        matches!(
            actual,
            Err(EnvironmentImportError::Unsupported(
                "环境全景必须为2:1且宽度至少2"
            ))
        ),
        "非法2:2读回头的实际结果为{actual:?}"
    );
}

#[test]
fn replacing_path_does_not_redirect_retained_file_owner() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.hdr");
    fs::write(&path, bytes("", 2, 1, [128, 128, 128, 127])).unwrap();
    let inspected = probe(&path);
    fs::rename(&path, dir.path().join("retained.hdr")).unwrap();
    fs::write(&path, bytes("", 2, 1, [128, 128, 128, 130])).unwrap();
    let retained = load(inspected).unwrap();
    let replacement =
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()).unwrap();
    assert_eq!(retained.rgba32f(), [[0.25, 0.25, 0.25, 1.0]; 2]);
    assert_eq!(replacement.rgba32f(), [[2.0, 2.0, 2.0, 1.0]; 2]);
}

#[test]
fn same_length_pixel_changes_are_not_falsely_claimed_immutable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pixels.hdr");
    fs::write(&path, bytes("EXPOSURE=6\n", 2, 1, [128, 128, 128, 127])).unwrap();
    let inspected = probe(&path);
    fs::write(&path, bytes("EXPOSURE=6\n", 2, 1, [128, 128, 128, 130])).unwrap();
    let actual = load(inspected).unwrap();
    assert_eq!(actual.rgba32f(), [[2.0, 2.0, 2.0, 1.0]; 2]);
    assert_eq!(
        actual.metadata().exposure_product().to_bits(),
        6_f64.to_bits()
    );
}

#[test]
fn two_headers_exact_peak_and_one_byte_rejection_precede_bad_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("short.hdr");
    let header = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n";
    fs::write(&path, header).unwrap();
    let mut context = EnvironmentImportContext {
        retained_source_bytes: 19,
        ..Default::default()
    };
    let h = context.header_allowance_bytes().unwrap();
    let required = (48_u128 * 2 + 2 * u128::from(h) + header.len() as u128 + 19) as u64;
    context.max_cpu_peak_bytes = required - 1;
    let inspected = EnvironmentImporter::probe(&path, &Default::default(), &context).unwrap();
    assert!(matches!(
        EnvironmentImporter::load_probed_payload(inspected, &Default::default(), &context),
        Err(EnvironmentImportError::Limit { resource: "HDR导入CPU峰值", required: r, max }) if r == required && max == required - 1
    ));
    context.max_cpu_peak_bytes = required;
    let inspected = EnvironmentImporter::probe(&path, &Default::default(), &context).unwrap();
    assert!(matches!(
        EnvironmentImporter::load_probed_payload(inspected, &Default::default(), &context),
        Err(EnvironmentImportError::Decode(_))
    ));
}

#[test]
fn probed_load_rechecks_current_dimension_and_header_limits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("limits.hdr");
    fs::write(&path, HDR).unwrap();
    let context = EnvironmentImportContext {
        max_dimension: 7,
        ..Default::default()
    };
    assert!(matches!(
        EnvironmentImporter::load_probed_payload(probe(&path), &Default::default(), &context),
        Err(EnvironmentImportError::Limit {
            resource: "HDR全景宽度",
            required: 8,
            max: 7
        })
    ));
    let context = EnvironmentImportContext {
        max_header_line_bytes: 8,
        ..Default::default()
    };
    assert!(matches!(
        EnvironmentImporter::load_probed_payload(probe(&path), &Default::default(), &context),
        Err(EnvironmentImportError::Limit { .. })
    ));
}

#[test]
fn header_allowance_overflow_and_probed_retained_overflow_are_structured() {
    for (max_header_bytes, max_header_line_bytes) in [(u64::MAX, 1), (1, u64::MAX)] {
        let context = EnvironmentImportContext {
            max_header_bytes,
            max_header_line_bytes,
            ..Default::default()
        };
        assert_eq!(
            context.header_allowance_bytes(),
            Err(EnvironmentImportError::CapacityOverflow)
        );
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("overflow.hdr");
    fs::write(&path, HDR).unwrap();
    let context = EnvironmentImportContext {
        retained_source_bytes: u64::MAX,
        ..Default::default()
    };
    assert_eq!(
        EnvironmentImporter::load_probed_payload(probe(&path), &Default::default(), &context),
        Err(EnvironmentImportError::CapacityOverflow)
    );
}

#[test]
fn bounded_probe_rejects_non_hdr_illegal_headers_and_oversized_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.exr");
    fs::write(&path, HDR).unwrap();
    assert!(matches!(
        EnvironmentImporter::probe(&path, &Default::default(), &Default::default()),
        Err(EnvironmentImportError::Unsupported(_))
    ));
    let path = dir.path().join("source.hdr");
    fs::write(&path, HDR).unwrap();
    let context = EnvironmentImportContext {
        max_file_bytes: HDR.len() as u64 - 1,
        ..Default::default()
    };
    assert!(matches!(
        EnvironmentImporter::probe(&path, &Default::default(), &context),
        Err(EnvironmentImportError::Limit {
            resource: "HDR源文件",
            ..
        })
    ));
    fs::write(&path, bytes("GAMMA=2.2\n", 2, 1, [128, 128, 128, 127])).unwrap();
    assert!(matches!(
        EnvironmentImporter::probe(&path, &Default::default(), &Default::default()),
        Err(EnvironmentImportError::Unsupported(_))
    ));
}
