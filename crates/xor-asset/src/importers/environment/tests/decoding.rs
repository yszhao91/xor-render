//! 独立制作的RGBE文件经真正HdrDecoder解码；EXPOSURE乘积3不作用于已编码像素。
use super::*;
#[test]
fn real_hdr_import_preserves_high_radiance_and_exposure_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("real.HDR");
    std::fs::write(&path, HDR).unwrap();
    let payload =
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()).unwrap();
    assert_eq!((payload.width(), payload.height()), (8, 4));
    let values = [0.25, 0.25, 2.0, 2.0, 10.0, 10.0, 1024.0, 1024.0];
    for row in payload.rgba32f().as_chunks::<8>().0 {
        for (actual, value) in row.iter().zip(values) {
            assert_eq!(*actual, [value, value, value, 1.0]);
        }
    }
    assert_eq!(payload.metadata().exposure_values(), [0.5, 6.0]);
    assert_eq!(payload.metadata().exposure_product(), 3.0);
    assert_eq!(payload.metadata().exposure_encoded(), ["0.5", "6"]);
    assert_eq!(
        payload.metadata().radiance_unit(),
        EnvironmentRadianceUnit::EncodedRelativeRadiance
    );
    assert_eq!(
        payload.metadata().colorimetry(),
        EnvironmentColorimetry::AssumedLinearRec709D65
    );
}
#[test]
fn odd_height_and_crlf_with_standard_primaries_are_accepted_without_resize() {
    let source = bytes(
        "PRIMARIES=0.64 0.33 0.30 0.60 0.15 0.06 0.3127 0.3290\nCOLORCORR=1 1 1\n",
        6,
        3,
        [128, 128, 128, 130],
    );
    let marker = source.windows(2).position(|p| p == b"\n\n").unwrap();
    let dimensions_end = source[marker + 2..]
        .iter()
        .position(|b| *b == b'\n')
        .unwrap()
        + marker
        + 3;
    let mut crlf = Vec::new();
    for byte in &source[..dimensions_end] {
        if *byte == b'\n' {
            crlf.push(b'\r');
        }
        crlf.push(*byte);
    }
    crlf.extend_from_slice(&source[dimensions_end..]);
    let payload = decode(&crlf).unwrap();
    assert_eq!(
        (payload.width(), payload.height(), payload.rgba32f().len()),
        (6, 3, 18)
    );
    assert_eq!(
        payload.metadata().colorimetry(),
        EnvironmentColorimetry::DeclaredLinearRec709D65
    );
    assert!(payload.rgba32f().iter().all(|p| *p == [2.0, 2.0, 2.0, 1.0]));
}
#[test]
fn minimum_panorama_decodes_and_exr_route_is_explicitly_unsupported() {
    let payload = decode(&bytes("", 2, 1, [128, 128, 128, 127])).unwrap();
    assert_eq!(payload.rgba32f(), [[0.25, 0.25, 0.25, 1.0]; 2]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.exr");
    std::fs::write(&path, HDR).unwrap();
    assert!(matches!(
        EnvironmentImporter::load_payload(&path, &Default::default(), &Default::default()),
        Err(EnvironmentImportError::Unsupported(_))
    ));
}
