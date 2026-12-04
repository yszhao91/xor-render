use super::super::EnvironmentSourceRows;

#[test]
fn npot_nonzero_origin_is_whole_image_range_and_padded_cost() {
    let bytes = vec![0; 37 * 3 * 8];
    let rows = EnvironmentSourceRows {
        full_extent: [37, 19],
        origin_y: 7,
        row_count: 3,
        data: &bytes,
    };
    assert!(rows.validate(65536).is_ok());
    assert_eq!(rows.source_byte_range().unwrap(), 7 * 296..10 * 296);
    assert_eq!(rows.padded_bytes().unwrap(), 3 * 512);
}

#[test]
fn maximum_source_one_batch_charges_exactly_eight_mib() {
    let bytes = vec![0; 4096 * 256 * 8];
    let rows = EnvironmentSourceRows {
        full_extent: [4096, 2048],
        origin_y: 1792,
        row_count: 256,
        data: &bytes,
    };
    assert!(rows.validate(65541).is_ok());
    assert_eq!(rows.padded_bytes().unwrap(), 8 * 1024 * 1024);
    assert_eq!(rows.source_byte_range().unwrap().end, 4096 * 2048 * 8);
}

#[test]
fn exact_length_and_actual_chunk_row_bound_are_required() {
    let bytes = vec![0; 2 * 8];
    let rows = EnvironmentSourceRows {
        full_extent: [2, 2],
        origin_y: 1,
        row_count: 1,
        data: &bytes,
    };
    assert!(rows.validate(256).is_ok());
    assert!(rows.validate(255).is_err());
    assert!(
        EnvironmentSourceRows {
            data: &bytes[..15],
            ..rows
        }
        .validate(256)
        .is_err()
    );
    let extra = vec![0; 17];
    assert!(
        EnvironmentSourceRows {
            data: &extra,
            ..rows
        }
        .validate(256)
        .is_err()
    );
}

#[test]
fn zero_oob_and_origin_overflow_reject_before_encoding() {
    let rows = EnvironmentSourceRows {
        full_extent: [2, 2],
        origin_y: 0,
        row_count: 1,
        data: &[0; 16],
    };
    for bad in [
        EnvironmentSourceRows {
            full_extent: [0, 2],
            ..rows
        },
        EnvironmentSourceRows {
            row_count: 0,
            ..rows
        },
        EnvironmentSourceRows {
            origin_y: 2,
            ..rows
        },
        EnvironmentSourceRows {
            origin_y: u32::MAX,
            ..rows
        },
    ] {
        assert!(bad.validate(65536).is_err());
    }
}

#[test]
fn whole_extent_overflow_and_unrepresentable_stride_reject() {
    let overflow = EnvironmentSourceRows {
        full_extent: [u32::MAX, u32::MAX],
        origin_y: 0,
        row_count: 1,
        data: &[],
    };
    assert!(overflow.source_byte_range().is_err());
    let stride = EnvironmentSourceRows {
        full_extent: [u32::MAX, 1],
        ..overflow
    };
    assert!(stride.validate_layout(u64::MAX).is_err());
}
