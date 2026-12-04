//! 头预算先于decoder，非法色彩/方向/数值/截断均显式拒绝。
use super::*;
use std::io::Cursor;
#[test]
fn bounded_header_never_consumes_unbounded_lines_or_total_bytes() {
    let source = format!("#?RADIANCE\nSOFTWARE={}\n", "a".repeat(100000));
    let context = EnvironmentImportContext {
        max_header_line_bytes: 32,
        ..Default::default()
    };
    let mut reader = Cursor::new(source.as_bytes());
    assert!(matches!(
        super::super::header::read(&mut reader, &context),
        Err(EnvironmentImportError::Limit {
            resource: "HDR单行",
            required: 33,
            max: 32
        })
    ));
    assert_eq!(reader.position(), 11 + 33);
    let source = format!("#?RADIANCE\n{}", "#abcde\n".repeat(100));
    let context = EnvironmentImportContext {
        max_header_bytes: 64,
        ..Default::default()
    };
    let mut reader = Cursor::new(source.as_bytes());
    assert!(matches!(
        super::super::header::read(&mut reader, &context),
        Err(EnvironmentImportError::Limit {
            resource: "HDR总头部",
            required: 65,
            max: 64
        })
    ));
    assert_eq!(reader.position(), 65);
}
#[test]
fn unsupported_color_and_metadata_are_rejected_before_pixel_decode() {
    for header in [
        "PRIMARIES=.67 .33 .21 .71 .14 .08 .3127 .3290\n",
        "COLORCORR=1 2 1\n",
        "COLORCORR=1 1\n",
        "GAMMA=2.2\n",
        "COLORSPACE=XYZ\n",
        "CUSTOM_COLOR=unknown\n",
        "PIXASPECT=2\n",
        "EXPOSURE=NaN\n",
        "EXPOSURE=0\n",
        "EXPOSURE=-1\n",
        "EXPOSURE=1e308\nEXPOSURE=2\n",
    ] {
        assert!(
            decode(&bytes(header, 2, 1, [128, 128, 128, 130])).is_err(),
            "{header}"
        );
    }
    let source = b"#?RADIANCE\nFORMAT=32-bit_rle_xyze\n\n-Y 1 +X 2\n";
    assert!(matches!(
        decode(source),
        Err(EnvironmentImportError::Unsupported("仅接受32-bit_rle_rgbe"))
    ));
}
#[test]
fn direction_dimensions_and_truncated_pixels_do_not_publish_payload() {
    for dimensions in [
        "+Y 1 +X 2",
        "-Y 1 -X 2",
        "-X 2 +Y 1",
        "-Y 1 +X 3",
        "-Y 0 +X 2",
        "-Y 2049 +X 4098",
    ] {
        let source = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n{dimensions}\n");
        assert!(decode(source.as_bytes()).is_err());
    }
    assert!(decode(&HDR[..HDR.len() - 1]).is_err());
    assert!(matches!(
        decode(&bytes("", 2, 1, [128, 0, 0, 145])),
        Err(EnvironmentImportError::InvalidSample { .. })
    ));
}
#[test]
fn procedural_payload_rejects_nan_negative_infinite_alpha_and_length() {
    for bad in [f32::NAN, f32::INFINITY, -0.001, 65505.0] {
        let mut values = [[0.25, 2.0, 10.0, 1.0]; 2];
        values[0][0] = bad;
        assert!(matches!(
            EnvironmentPayload::from_rgba32f(2, 1, values.to_vec().into(), Default::default()),
            Err(EnvironmentImportError::InvalidSample { .. })
        ));
    }
    for alpha in [0.0, 0.5, 2.0] {
        assert!(EnvironmentPayload::from_rgba32f(
            2,
            1,
            vec![[0.0, 0.0, 0.0, alpha]; 2].into(),
            Default::default()
        )
        .is_err());
    }
    assert!(
        EnvironmentPayload::from_rgba32f(2, 1, vec![[1.0; 4]].into(), Default::default()).is_err()
    );
}
